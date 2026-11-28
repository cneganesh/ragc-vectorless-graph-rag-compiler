use lopdf::{
    content::{Content, Operation},
    dictionary, Document, Object, Stream,
};
use ragc::{compile, ingest_pdf, run, update, Node, OutputFormat};
use std::{collections::HashMap, fs, path::Path, time::Instant};

const PAGES: usize = 300;
const SCHEMA: &str = "tests/fixtures/schema.yaml";

fn write_pdf(path: &Path) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font_id } });
    let mut children = Vec::new();
    for page in 1..=PAGES {
        let statement = match page {
            1..=240 => format!("Employee{page:03} is a Person who works at Department{page:03}."),
            241..=270 => {
                format!("Employee{page:03} is a Person on the payroll of Department{page:03}.")
            }
            _ => format!("Employee{page:03} is a Person who does not work at Department{page:03}."),
        };
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 10.into()]),
                Operation::new("Td", vec![30.into(), 740.into()]),
                Operation::new("Tj", vec![Object::string_literal(statement)]),
                Operation::new("ET", vec![]),
            ],
        };
        let stream = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => stream,
        });
        children.push(Object::Reference(page_id));
    }
    doc.objects.insert(
        pages_id,
        dictionary! {
            "Type" => "Pages",
            "Count" => PAGES as i64,
            "Kids" => children,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => resources,
        }
        .into(),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();
    doc.save(path).unwrap();
}

fn query_nodes(workspace: &Path, question: &str) -> Vec<Node> {
    let json = run(workspace, question, OutputFormat::Json).unwrap();
    serde_json::from_str(&json).unwrap()
}

fn grade(workspace: &Path, backend: &str) -> (usize, usize, usize) {
    let people: HashMap<_, _> = query_nodes(workspace, "entities Person")
        .into_iter()
        .map(|node| (node.properties["name"].clone(), node.id))
        .collect();
    let organizations: HashMap<_, _> = query_nodes(workspace, "entities Organization")
        .into_iter()
        .map(|node| (node.id, node.properties["name"].clone()))
        .collect();
    assert_eq!(people.len(), PAGES);
    let (mut explicit, mut paraphrased, mut false_edges) = (0, 0, 0);
    let started = Instant::now();
    for page in 1..=PAGES {
        let person = &people[&format!("Employee{page:03}")];
        let neighbors = query_nodes(
            workspace,
            &format!("neighbors {person} where relation=employed_by"),
        );
        match neighbors.as_slice() {
            [] => {}
            [node]
                if page <= 270
                    && organizations.get(&node.id) == Some(&format!("Department{page:03}")) =>
            {
                if page <= 240 {
                    explicit += 1;
                } else {
                    paraphrased += 1;
                }
            }
            _ => false_edges += 1,
        }
    }
    println!(
        "{backend}: {explicit}/240 explicit and {paraphrased}/30 paraphrased employers, {false_edges} wrong or unexpected answers across {PAGES} queries in {:.3}s; page citations absent",
        started.elapsed().as_secs_f64()
    );
    assert_eq!(explicit, 240);
    assert_eq!(false_edges, 0);
    (explicit, paraphrased, false_edges)
}

#[test]
fn compiles_and_queries_300_page_text_pdf_with_both_backends() {
    let scratch = tempfile::tempdir().unwrap();
    let pdf = scratch.path().join("directory.pdf");
    let workspace = scratch.path().join("directory.rag");
    write_pdf(&pdf);

    let started = Instant::now();
    compile(&pdf, Path::new(SCHEMA), &workspace).unwrap();
    println!(
        "300 pages, {} PDF bytes, compile {:.3}s",
        fs::metadata(&pdf).unwrap().len(),
        started.elapsed().as_secs_f64()
    );

    let binary = workspace.with_extension("bin");
    assert!(binary.exists());
    let binary_result = grade(&workspace, "binary");
    fs::rename(&binary, scratch.path().join("saved.bin")).unwrap();
    assert_eq!(binary_result, grade(&workspace, "JSONL"));
}

#[test]
fn unreadable_pdf_fails_compile_and_preserves_existing_workspace_on_update() {
    let scratch = tempfile::tempdir().unwrap();
    let pdf = scratch.path().join("invalid.pdf");
    fs::write(&pdf, b"not a PDF").unwrap();
    assert!(ingest_pdf(&pdf).is_err());

    let workspace = scratch.path().join("test.rag");
    let schema = Path::new(SCHEMA);
    let error = compile(&pdf, schema, &workspace).unwrap_err();
    assert!(error.contains("invalid.pdf"), "{error}");
    assert!(!workspace.exists());

    compile(
        Path::new("tests/fixtures/docs/example.txt"),
        schema,
        &workspace,
    )
    .unwrap();
    let binary = workspace.with_extension("bin");
    let before = fs::read(&binary).unwrap();
    assert!(update(&pdf, &workspace, None).is_err());
    assert_eq!(fs::read(&binary).unwrap(), before);
}
