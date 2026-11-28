use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Relation {
    Owner,
    DependsOn,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fact {
    pub(crate) service: String,
    pub(crate) relation: Relation,
    pub(crate) value: String,
}

#[derive(Serialize, PartialEq, Eq)]
struct Citation {
    file: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    document: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    snapshot: Option<SnapshotCitation>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub(crate) source: String,
    pub(crate) version: String,
    pub(crate) file: PathBuf,
    pub(crate) effective_at: u64,
    pub(crate) expires_at: u64,
    pub(crate) audience: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
struct SnapshotCitation {
    source: String,
    version: String,
    effective_at: u64,
    expires_at: u64,
}

pub(crate) fn load_snapshots(manifest: &Path) -> Result<Vec<Snapshot>, String> {
    let contents =
        std::fs::read(manifest).map_err(|error| format!("{}: {error}", manifest.display()))?;
    let snapshots: Vec<Snapshot> = serde_json::from_slice(&contents)
        .map_err(|error| format!("{}: {error}", manifest.display()))?;
    let mut versions = BTreeSet::new();
    let mut effective_times = BTreeSet::new();
    for snapshot in &snapshots {
        if snapshot.source.trim().is_empty()
            || snapshot.version.trim().is_empty()
            || snapshot.file.as_os_str().is_empty()
            || snapshot.effective_at >= snapshot.expires_at
            || snapshot
                .audience
                .iter()
                .any(|group| group.trim().is_empty())
        {
            return Err("Invalid catalog snapshot metadata".into());
        }
        if !versions.insert((&snapshot.source, &snapshot.version))
            || !effective_times.insert((&snapshot.source, snapshot.effective_at))
        {
            return Err("Duplicate catalog snapshot version or effective time".into());
        }
    }
    Ok(snapshots)
}

/// Use a trusted manifest and the groups established by the calling application.
pub fn answer_catalog_at(
    manifest: &Path,
    as_of: u64,
    groups: &[String],
    question: CatalogQuestion<'_>,
) -> Result<CatalogAnswer, String> {
    let snapshots = load_snapshots(manifest)?;
    let mut latest = BTreeMap::<&str, &Snapshot>::new();
    for snapshot in &snapshots {
        if snapshot.effective_at <= as_of
            && latest
                .get(snapshot.source.as_str())
                .map_or(true, |current| current.effective_at < snapshot.effective_at)
        {
            latest.insert(&snapshot.source, snapshot);
        }
    }

    let base = manifest.parent().unwrap_or(Path::new(""));
    let mut claims = BTreeMap::<String, Vec<Citation>>::new();
    for snapshot in latest.values() {
        if as_of >= snapshot.expires_at
            || !snapshot.audience.iter().any(|group| groups.contains(group))
        {
            continue;
        }

        let mut source_claims = BTreeMap::new();
        collect_source(&base.join(&snapshot.file), question, &mut source_claims)?;
        let provenance = SnapshotCitation {
            source: snapshot.source.clone(),
            version: snapshot.version.clone(),
            effective_at: snapshot.effective_at,
            expires_at: snapshot.expires_at,
        };
        for (value, mut citations) in source_claims {
            for citation in &mut citations {
                citation.file = snapshot.file.clone();
                citation.snapshot = Some(provenance.clone());
            }
            claims.entry(value).or_default().append(&mut citations);
        }
    }
    Ok(finish_answer(claims, question))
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
        collect_source(path, question, &mut claims)?;
    }
    Ok(finish_answer(claims, question))
}

fn collect_source(
    path: &Path,
    question: CatalogQuestion<'_>,
    claims: &mut BTreeMap<String, Vec<Citation>>,
) -> Result<(), String> {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("yaml" | "yml") => collect_descriptors(path, false, question, claims),
        Some("json") => collect_descriptors(path, true, question, claims),
        _ => collect_claims(path, question, claims),
    }
}

fn finish_answer(
    claims: BTreeMap<String, Vec<Citation>>,
    question: CatalogQuestion<'_>,
) -> CatalogAnswer {
    let status = match claims.len() {
        0 => Status::Unverified,
        2.. if matches!(question, CatalogQuestion::Owner { .. }) => Status::Conflicting,
        _ => Status::Verified,
    };
    let claims = claims
        .into_iter()
        .map(|(value, evidence)| Claim { value, evidence })
        .collect();
    CatalogAnswer { status, claims }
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
                line: Some(position),
                document: None,
                snapshot: None,
            });
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Descriptor {
    #[serde(rename = "apiVersion")]
    api_version: String,
    kind: String,
    metadata: Metadata,
    spec: Option<DescriptorSpec>,
}

#[derive(Deserialize)]
struct Metadata {
    name: String,
    namespace: Option<String>,
}

#[derive(Deserialize)]
struct DescriptorSpec {
    owner: Option<String>,
    #[serde(rename = "dependsOn", default)]
    depends_on: Vec<String>,
}

fn collect_descriptors(
    path: &Path,
    json: bool,
    question: CatalogQuestion<'_>,
    claims: &mut BTreeMap<String, Vec<Citation>>,
) -> Result<(), String> {
    let contents = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut descriptors = Vec::new();
    if json {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum JsonCatalog {
            Single(Descriptor),
            Multiple(Vec<Descriptor>),
        }
        let catalog =
            serde_json::from_str(&contents).map_err(|e| format!("{}: {e}", path.display()))?;
        descriptors = match catalog {
            JsonCatalog::Single(descriptor) => vec![Some(descriptor)],
            JsonCatalog::Multiple(items) => items.into_iter().map(Some).collect(),
        };
    } else {
        for (index, document) in serde_yaml::Deserializer::from_str(&contents).enumerate() {
            let descriptor = Option::<Descriptor>::deserialize(document)
                .map_err(|e| format!("{} document {}: {e}", path.display(), index + 1))?;
            descriptors.push(descriptor);
        }
    }
    for (index, descriptor) in descriptors.into_iter().enumerate() {
        let Some(descriptor) = descriptor else {
            continue;
        };
        if descriptor.api_version != "backstage.io/v1alpha1"
            || !matches!(
                descriptor.kind.to_ascii_lowercase().as_str(),
                "component" | "resource"
            )
        {
            continue;
        }
        let namespace = descriptor
            .metadata
            .namespace
            .as_deref()
            .unwrap_or("default");
        let service = entity_reference(&descriptor.metadata.name, &descriptor.kind, namespace);
        let Some(spec) = descriptor.spec else {
            continue;
        };
        for (relation, raw_value) in spec
            .owner
            .into_iter()
            .map(|value| (Relation::Owner, value))
            .chain(
                spec.depends_on
                    .into_iter()
                    .map(|value| (Relation::DependsOn, value)),
            )
        {
            let (kind, default_namespace) = match relation {
                Relation::Owner => ("group", "default"),
                Relation::DependsOn => ("component", namespace),
            };
            let fact = Fact {
                service: service.clone(),
                relation,
                value: entity_reference(&raw_value, kind, default_namespace),
            };
            if let Some(value) = matching_value(&fact, question) {
                let evidence = claims.entry(value.to_string()).or_default();
                let citation = Citation {
                    file: path.to_path_buf(),
                    line: None,
                    document: Some(index + 1),
                    snapshot: None,
                };
                if evidence.last() != Some(&citation) {
                    evidence.push(citation);
                }
            }
        }
    }
    Ok(())
}

fn entity_reference(value: &str, kind: &str, namespace: &str) -> String {
    let (kind, name) = value.trim().split_once(':').unwrap_or((kind, value.trim()));
    let (namespace, name) = name.split_once('/').unwrap_or((namespace, name));
    format!("{kind}:{namespace}/{name}").to_ascii_lowercase()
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
