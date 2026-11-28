//! Build and query the first portable service-operations snapshot format.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{params, Connection, OpenFlags, Row};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::catalog::{load_snapshots, Fact, Relation};

const APPLICATION_ID: i32 = 0x5241_4743;
const VERSION: i32 = 1;
const MAX_PROOFS: usize = 1000;
const SCHEMA: &str = "
    CREATE TABLE source (
        id INTEGER PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL,
        file TEXT NOT NULL, sha256 TEXT NOT NULL, effective_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL, audience TEXT NOT NULL,
        UNIQUE (name, version), UNIQUE (name, effective_at)
    );
    CREATE TABLE fact (
        id INTEGER PRIMARY KEY, source_id INTEGER NOT NULL REFERENCES source(id),
        service TEXT NOT NULL, relation TEXT NOT NULL CHECK (relation IN ('owner', 'depends_on')),
        value TEXT NOT NULL, page INTEGER, line INTEGER, excerpt TEXT NOT NULL,
        CHECK ((page IS NULL) <> (line IS NULL))
    );
    CREATE INDEX fact_lookup ON fact(relation, service, source_id);
";

#[derive(Default, Serialize)]
pub struct BuildReport {
    sources: usize,
    facts: usize,
    pdf_pages: usize,
    textless_pdf_pages: usize,
    unrecognized_lines: usize,
}

#[derive(Serialize)]
pub struct Evidence {
    source: String,
    version: String,
    file: String,
    sha256: String,
    page: Option<u32>,
    line: Option<u64>,
    excerpt: String,
}

#[derive(Serialize)]
pub struct OwnershipProof {
    dependency: String,
    owner: String,
    evidence: [Evidence; 2],
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Verified,
    Unverified,
    Conflicting,
}

#[derive(Serialize)]
pub struct Answer {
    status: Status,
    service: String,
    as_of: u64,
    missing_owners: Vec<String>,
    proofs: Vec<OwnershipProof>,
}

/// Compile trusted manifest inputs into a new immutable artifact. Existing outputs are preserved.
pub fn compile(manifest: &Path, output: &Path) -> Result<BuildReport, String> {
    if output.extension().and_then(|extension| extension.to_str()) != Some("ragc") {
        return Err("Snapshot output must have the .ragc extension".into());
    }
    let snapshots = load_snapshots(manifest)?;
    if snapshots.is_empty() {
        return Err("At least one snapshot source is required".into());
    }
    let base = manifest.parent().unwrap_or(Path::new(""));
    let directory = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staging = tempfile::NamedTempFile::new_in(directory)
        .map_err(|error| format!("Could not stage snapshot: {error}"))?;
    let mut db = Connection::open(staging.path()).map_err(|error| error.to_string())?;
    db.pragma_update(None, "foreign_keys", true)
        .map_err(|error| error.to_string())?;
    db.pragma_update(None, "application_id", APPLICATION_ID)
        .map_err(|error| error.to_string())?;
    db.pragma_update(None, "user_version", VERSION)
        .map_err(|error| error.to_string())?;
    let tx = db.transaction().map_err(|error| error.to_string())?;
    tx.execute_batch(SCHEMA)
        .map_err(|error| error.to_string())?;
    let mut report = BuildReport::default();

    for snapshot in snapshots {
        let path = base.join(&snapshot.file);
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let file = snapshot
            .file
            .to_str()
            .ok_or("Source file name must be UTF-8")?;
        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        let audience =
            serde_json::to_string(&snapshot.audience).map_err(|error| error.to_string())?;
        tx.execute(
            "INSERT INTO source(name, version, file, sha256, effective_at, expires_at, audience)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                snapshot.source,
                snapshot.version,
                file,
                sha256,
                snapshot.effective_at,
                snapshot.expires_at,
                audience
            ],
        )
        .map_err(|error| error.to_string())?;
        let source_id = tx.last_insert_rowid();
        let mut insert = tx
            .prepare(
                "INSERT INTO fact(source_id, service, relation, value, page, line, excerpt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )
            .map_err(|error| error.to_string())?;
        let mut record = |fact: Fact, page: Option<u32>, line: Option<u64>, excerpt: &str| {
            let relation = match fact.relation {
                Relation::Owner => "owner",
                Relation::DependsOn => "depends_on",
            };
            let service = fact.service.trim();
            let value = fact.value.trim();
            if service.is_empty() || value.is_empty() {
                return Err("Fact service and value must be nonempty".into());
            }
            insert
                .execute(params![
                    source_id, service, relation, value, page, line, excerpt
                ])
                .map(|_| ())
                .map_err(|error| error.to_string())
        };
        read_facts(&path, &bytes, &mut report, &mut record)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        report.sources += 1;
    }

    tx.commit().map_err(|error| error.to_string())?;
    let integrity: String = db
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if integrity != "ok" {
        return Err(format!("Snapshot integrity check failed: {integrity}"));
    }
    db.close().map_err(|(_, error)| error.to_string())?;
    staging
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    staging
        .persist_noclobber(output)
        .map_err(|error| format!("Could not publish {}: {error}", output.display()))?;
    Ok(report)
}

fn read_facts(
    path: &Path,
    bytes: &[u8],
    report: &mut BuildReport,
    record: &mut impl FnMut(Fact, Option<u32>, Option<u64>, &str) -> Result<(), String>,
) -> Result<(), String> {
    let extension = path
        .extension()
        .and_then(|suffix| suffix.to_str())
        .unwrap_or("");
    if extension.eq_ignore_ascii_case("csv") {
        let mut csv = csv::Reader::from_reader(bytes);
        let headers = csv.headers().map_err(|error| error.to_string())?.clone();
        let fields: BTreeSet<_> = headers.iter().collect();
        if headers.len() != 3 || fields != BTreeSet::from(["service", "relation", "value"]) {
            return Err("Expected CSV headers service, relation, and value".into());
        }
        let mut row = csv::StringRecord::new();
        while csv
            .read_record(&mut row)
            .map_err(|error| error.to_string())?
        {
            let fact = row
                .deserialize(Some(&headers))
                .map_err(|error| error.to_string())?;
            let position = row.position().ok_or("Missing CSV row position")?;
            let excerpt = std::str::from_utf8(
                &bytes[position.byte() as usize..csv.position().byte() as usize],
            )
            .map_err(|error| error.to_string())?
            .trim_end_matches(['\r', '\n']);
            record(fact, None, Some(position.line()), excerpt)?;
            report.facts += 1;
        }
        return Ok(());
    }

    let markdown = extension.eq_ignore_ascii_case("md");
    let mut scan = |text: &str, page: Option<u32>| -> Result<(), String> {
        let mut scope = MarkdownScope::Prose;
        for (offset, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let fact = if markdown {
                markdown_fact(line, &mut scope)
            } else {
                parse_statement(line)
            };
            let Some(fact) = fact else {
                report.unrecognized_lines += 1;
                continue;
            };
            record(
                fact,
                page,
                page.is_none().then_some(offset as u64 + 1),
                line,
            )?;
            report.facts += 1;
        }
        Ok(())
    };
    if extension.eq_ignore_ascii_case("txt") || extension.eq_ignore_ascii_case("md") {
        return scan(
            std::str::from_utf8(bytes).map_err(|error| error.to_string())?,
            None,
        );
    }
    if !extension.eq_ignore_ascii_case("pdf") {
        return Err(format!("Unsupported snapshot source type: {extension}"));
    }
    let pdf = lopdf::Document::load_mem(bytes).map_err(|error| error.to_string())?;
    let mut pages = 0;
    let mut textless_pages = 0;
    for page in pdf.get_pages().into_keys() {
        let text = pdf
            .extract_text(&[page])
            .map_err(|error| format!("Page {page}: {error}"))?;
        pages += 1;
        textless_pages += usize::from(text.trim().is_empty());
        scan(&text, Some(page))?;
    }
    if pages == textless_pages {
        return Err("PDF has no extractable text".into());
    }
    report.pdf_pages += pages;
    report.textless_pdf_pages += textless_pages;
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkdownScope {
    Prose,
    OtherFence,
    Mermaid,
    ServiceDiagram,
}

fn markdown_fact(line: &str, scope: &mut MarkdownScope) -> Option<Fact> {
    if line.starts_with("```") {
        *scope = match (*scope, line) {
            (MarkdownScope::Prose, "```mermaid") => MarkdownScope::Mermaid,
            (MarkdownScope::Prose, _) => MarkdownScope::OtherFence,
            (_, "```") => MarkdownScope::Prose,
            (current, _) => current,
        };
        return None;
    }
    match *scope {
        MarkdownScope::Prose => parse_statement(line),
        MarkdownScope::Mermaid if line == "subgraph Service Diagram" => {
            *scope = MarkdownScope::ServiceDiagram;
            None
        }
        MarkdownScope::ServiceDiagram if line == "end" => {
            *scope = MarkdownScope::Mermaid;
            None
        }
        MarkdownScope::ServiceDiagram => parse_diagram_edge(line),
        _ => None,
    }
}

fn parse_diagram_edge(line: &str) -> Option<Fact> {
    let mut tokens = line.split_ascii_whitespace();
    let (service, edge, value) = (tokens.next()?, tokens.next()?, tokens.next()?);
    if tokens.next().is_some() || !is_identifier(service) || !is_identifier(value) {
        return None;
    }
    let (arrow, label) = edge
        .split_once('|')
        .map_or((edge, None), |(arrow, label)| (arrow, Some(label)));
    if label.is_some_and(|label| {
        label
            .strip_suffix('|')
            .is_none_or(|text| text.is_empty() || text.contains('|'))
    }) {
        return None;
    }
    let stem = arrow.strip_suffix('>')?;
    if stem.len() < 2 || !stem.bytes().all(|byte| byte == b'-') {
        return None;
    }
    Some(Fact {
        service: service.to_ascii_lowercase(),
        relation: Relation::DependsOn,
        value: value.to_ascii_lowercase(),
    })
}

fn is_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

fn parse_statement(line: &str) -> Option<Fact> {
    let statement = line.strip_suffix('.')?;
    let (service, value, relation) =
        if let Some((service, value)) = statement.split_once(" depends on ") {
            (service, value, Relation::DependsOn)
        } else {
            let (service, value) = statement.split_once(" is owned by ")?;
            (service, value, Relation::Owner)
        };
    // The starter profile accepts compact identifiers rather than interpreting arbitrary prose.
    (is_identifier(service) && is_identifier(value)).then(|| Fact {
        service: service.into(),
        relation,
        value: value.into(),
    })
}

/// Answer from the authorized evidence for a specific time. The host supplies trusted groups.
pub fn dependency_owners(
    artifact: &Path,
    service: &str,
    as_of: u64,
    groups: &[String],
) -> Result<Answer, String> {
    let db = Connection::open_with_flags(artifact, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| error.to_string())?;
    db.pragma_update(None, "trusted_schema", false)
        .map_err(|error| error.to_string())?;
    let application: i32 = db
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .map_err(|error| error.to_string())?;
    let version: i32 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if application != APPLICATION_ID || version != VERSION {
        return Err("Unsupported RAGC snapshot format".into());
    }
    let audience = serde_json::to_string(groups).map_err(|error| error.to_string())?;
    let mut statement = db
        .prepare(
            "WITH visible AS MATERIALIZED (
            SELECT f.*, s.name, s.version, s.file, s.sha256
            FROM source s JOIN fact f ON f.source_id = s.id
            WHERE s.effective_at <= ?1 AND ?1 < s.expires_at
              AND NOT EXISTS (
                  SELECT 1 FROM source newer
                  WHERE newer.name = s.name AND newer.effective_at > s.effective_at
                    AND newer.effective_at <= ?1
              )
              AND EXISTS (
                  SELECT 1 FROM json_each(s.audience) allowed
                  JOIN json_each(?2) caller ON allowed.value = caller.value
              )
        )
        SELECT d.value, o.value,
               d.name, d.version, d.file, d.sha256, d.page, d.line, d.excerpt,
               o.name, o.version, o.file, o.sha256, o.page, o.line, o.excerpt
        FROM visible d LEFT JOIN visible o ON o.service = d.value AND o.relation = 'owner'
        WHERE d.service = ?3 AND d.relation = 'depends_on'
        ORDER BY d.value, o.value, d.id, o.id LIMIT ?4",
        )
        .map_err(|error| error.to_string())?;
    let mut rows = statement
        .query(params![as_of, audience, service, MAX_PROOFS as i64 + 1])
        .map_err(|error| error.to_string())?;
    let mut proofs = Vec::new();
    let mut missing = BTreeSet::new();
    let mut owners = BTreeMap::<String, BTreeSet<String>>::new();
    let mut paths = 0;
    while let Some(row) = rows.next().map_err(|error| error.to_string())? {
        paths += 1;
        if paths > MAX_PROOFS {
            return Err("Query exceeded the snapshot proof budget".into());
        }
        let dependency: String = row.get(0).map_err(|error| error.to_string())?;
        let owner: Option<String> = row.get(1).map_err(|error| error.to_string())?;
        if let Some(owner) = owner {
            owners
                .entry(dependency.clone())
                .or_default()
                .insert(owner.clone());
            let evidence = [read_evidence(row, 2), read_evidence(row, 9)];
            let [first, second] = evidence;
            proofs.push(OwnershipProof {
                dependency,
                owner,
                evidence: [
                    first.map_err(|error| error.to_string())?,
                    second.map_err(|error| error.to_string())?,
                ],
            });
        } else {
            missing.insert(dependency);
        }
    }
    let status = if owners.values().any(|names| names.len() > 1) {
        Status::Conflicting
    } else if proofs.is_empty() || !missing.is_empty() {
        Status::Unverified
    } else {
        Status::Verified
    };
    Ok(Answer {
        status,
        service: service.into(),
        as_of,
        missing_owners: missing.into_iter().collect(),
        proofs,
    })
}

fn read_evidence(row: &Row<'_>, start: usize) -> rusqlite::Result<Evidence> {
    Ok(Evidence {
        source: row.get(start)?,
        version: row.get(start + 1)?,
        file: row.get(start + 2)?,
        sha256: row.get(start + 3)?,
        page: row.get(start + 4)?,
        line: row.get(start + 5)?,
        excerpt: row.get(start + 6)?,
    })
}
