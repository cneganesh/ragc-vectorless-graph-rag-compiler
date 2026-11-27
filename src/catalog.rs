use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum Relation {
    Owner,
    DependsOn,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fact {
    service: String,
    relation: Relation,
    value: String,
}

#[derive(Serialize)]
struct Citation {
    file: PathBuf,
    line: u64,
}

#[derive(Serialize)]
struct Claim {
    value: String,
    evidence: Vec<Citation>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Verified,
    Conflicting,
    Unverified,
}

#[derive(Serialize)]
pub struct CatalogAnswer {
    status: Status,
    claims: Vec<Claim>,
}

#[derive(Clone, Copy)]
pub enum CatalogQuestion<'a> {
    Owner { service: &'a str },
    Dependents { service: &'a str },
    Dependency { service: &'a str, target: &'a str },
}

pub fn answer_catalog(
    sources: &[PathBuf],
    question: CatalogQuestion<'_>,
) -> Result<CatalogAnswer, String> {
    if sources.is_empty() {
        return Err("At least one catalog source is required".into());
    }
    let mut claims = BTreeMap::<String, Vec<Citation>>::new();
    let mut paths = sources.to_vec();
    paths.sort();
    paths.dedup();
    for path in &paths {
        collect_claims(path, question, &mut claims)?;
    }
    let status = match claims.len() {
        0 => Status::Unverified,
        2.. if matches!(question, CatalogQuestion::Owner { .. }) => Status::Conflicting,
        _ => Status::Verified,
    };
    let claims = claims
        .into_iter()
        .map(|(value, evidence)| Claim { value, evidence })
        .collect();
    Ok(CatalogAnswer { status, claims })
}

fn collect_claims(
    path: &Path,
    question: CatalogQuestion<'_>,
    claims: &mut BTreeMap<String, Vec<Citation>>,
) -> Result<(), String> {
    let source_error = |error: csv::Error| format!("{}: {}", path.display(), error);
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)
        .map_err(source_error)?;
    let headers = reader.headers().map_err(source_error)?;
    if !headers.iter().eq(["service", "relation", "value"]) {
        return Err(format!(
            "{}: expected service,relation,value header",
            path.display()
        ));
    }
    let mut record = csv::StringRecord::new();
    while reader.read_record(&mut record).map_err(source_error)? {
        let position = record.position().expect("CSV reader position").line();
        let fact: Fact = record.deserialize(None).map_err(source_error)?;
        if fact.service.is_empty() || fact.value.is_empty() {
            return Err(format!(
                "{}: service and value must be nonempty",
                path.display()
            ));
        }
        if let Some(value) = matching_value(&fact, question) {
            claims.entry(value.to_string()).or_default().push(Citation {
                file: path.to_path_buf(),
                line: position,
            });
        }
    }
    Ok(())
}

fn matching_value<'a>(fact: &'a Fact, question: CatalogQuestion<'_>) -> Option<&'a str> {
    match question {
        CatalogQuestion::Owner { service }
            if fact.relation == Relation::Owner && fact.service == service =>
        {
            Some(&fact.value)
        }
        CatalogQuestion::Dependents { service }
            if fact.relation == Relation::DependsOn && fact.value == service =>
        {
            Some(&fact.service)
        }
        CatalogQuestion::Dependency { service, target }
            if fact.relation == Relation::DependsOn
                && fact.service == service
                && fact.value == target =>
        {
            Some(&fact.value)
        }
        _ => None,
    }
}
