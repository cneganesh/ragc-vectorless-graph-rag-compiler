use std::fmt::Write;
use std::path::PathBuf;

use ragc::catalog::{answer_catalog, CatalogQuestion};
use serde_json::{json, Value};

#[test]
fn catalog_accuracy_by_source_format() {
    const FILES: usize = 8;
    const RECORDS_PER_FILE: usize = 512;
    let root = tempfile::tempdir().unwrap();

    for format in ["csv", "yaml", "json"] {
        let mut sources: Vec<PathBuf> = Vec::new();
        for partition in 0..FILES {
            let file = root.path().join(format!("{partition}.{format}"));
            let mut contents = String::new();
            if format == "csv" {
                contents.push_str("service,relation,value\n");
            } else if format == "json" {
                contents.push('[');
            }
            for offset in 0..RECORDS_PER_FILE {
                let id = partition * RECORDS_PER_FILE + offset;
                let team = id % 31;
                match format {
                    "csv" => {
                        writeln!(contents, "service-{id},owner,team-{team}").unwrap();
                        writeln!(contents, "service-{id},depends_on,hub-{partition}").unwrap();
                    }
                    "yaml" => {
                        writeln!(
                            contents,
                            "---\napiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: service-{id}\nspec:\n  owner: team-{team}\n  dependsOn: [hub-{partition}]"
                        ).unwrap();
                    }
                    _ => {
                        if offset != 0 {
                            contents.push(',');
                        }
                        write!(
                            contents,
                            "{}",
                            json!({
                                "apiVersion": "backstage.io/v1alpha1",
                                "kind": "Component",
                                "metadata": {"name": format!("service-{id}")},
                                "spec": {
                                    "owner": format!("team-{team}"),
                                    "dependsOn": [format!("hub-{partition}")]
                                }
                            })
                        )
                        .unwrap();
                    }
                }
            }
            if format == "json" {
                contents.push(']');
            }
            std::fs::write(&file, contents).unwrap();
            sources.push(file);
        }

        let component = |name: String| {
            if format == "csv" {
                name
            } else {
                format!("component:default/{name}")
            }
        };
        let mut correct = 0;
        let mut total = 0;
        for partition in 0..FILES {
            let offset = (partition * 59 + 13) % RECORDS_PER_FILE;
            let id = partition * RECORDS_PER_FILE + offset;
            let service = component(format!("service-{id}"));
            let hub = component(format!("hub-{partition}"));
            let unknown = component("unknown".into());
            let team = if format == "csv" {
                format!("team-{}", id % 31)
            } else {
                format!("group:default/team-{}", id % 31)
            };
            let dependents = (partition * RECORDS_PER_FILE..(partition + 1) * RECORDS_PER_FILE)
                .map(|id| component(format!("service-{id}")))
                .collect::<Vec<_>>();
            for (question, status, mut expected) in [
                (
                    CatalogQuestion::Owner { service: &service },
                    "verified",
                    vec![team],
                ),
                (
                    CatalogQuestion::Dependency {
                        service: &service,
                        target: &hub,
                    },
                    "verified",
                    vec![hub.clone()],
                ),
                (
                    CatalogQuestion::Dependency {
                        service: &service,
                        target: &unknown,
                    },
                    "unverified",
                    vec![],
                ),
                (
                    CatalogQuestion::Dependents { service: &hub },
                    "verified",
                    dependents,
                ),
            ] {
                total += 1;
                expected.sort();
                let answer =
                    serde_json::to_value(answer_catalog(&sources, question).unwrap()).unwrap();
                let claims = answer["claims"].as_array().unwrap();
                let actual: Vec<_> = claims
                    .iter()
                    .map(|claim| claim["value"].as_str().unwrap())
                    .collect();
                if answer["status"] == status && actual == expected {
                    correct += 1;
                }
                for claim in claims {
                    let citation = &claim["evidence"][0];
                    assert_eq!(
                        citation["file"],
                        serde_json::to_value(&sources[partition]).unwrap()
                    );
                    let expected_offset = if matches!(question, CatalogQuestion::Dependents { .. })
                    {
                        let name = claim["value"].as_str().unwrap();
                        name.rsplit('-').next().unwrap().parse::<usize>().unwrap()
                            % RECORDS_PER_FILE
                    } else {
                        offset
                    };
                    let (key, expected_position) = if format == "csv" {
                        let relation_offset =
                            usize::from(!matches!(question, CatalogQuestion::Owner { .. }));
                        ("line", expected_offset * 2 + 2 + relation_offset)
                    } else {
                        ("document", expected_offset + 1)
                    };
                    assert_eq!(citation[key], Value::from(expected_position));
                }
            }
        }
        println!(
            "{format}: {correct}/{total} exact answers across {FILES} files and {} facts",
            FILES * RECORDS_PER_FILE * 2
        );
        assert_eq!(correct, total, "{format} exact answers");
    }
}
