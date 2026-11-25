# `ragc` Integration, Test, and Run Manual

**Version:** 0.1 Alpha  
**Compatibility:** Rust 1.75+ (stable)

---

## 1. Prerequisites

| Tool | Version | Install |
|---|---|---|
| **Rust** | ≥ 1.75 | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh` |
| **PDF support** | poppler utils | `apt install poppler-utils` or `choco install poppler` |
| **ONNX model** | domain_scorer.onnx | See training section below |

---

## 2. Clone & Build

```bash
git clone https://github.com/yourorg/ragc.git
cd ragc
cargo build --release
```

Binary appears at `target/release/ragc`.

---

## 3. Prepare Schema (`schema.yaml`)

```yaml
entities:
  Person:
    properties: [name, email]
  Organization:
    properties: [name, sector, ticker]
  Product:
    properties: [name, category, price]

relations:
  signs:
    from: Organization
    to: Product
  employs:
    from: Organization
    to: Person
  uses:
    from: Person
    to: Product
```

---

## 4. Compile Documents

```bash
# Single file
./target/release/ragc compile \
  --input docs/contracts.pdf \
  --schema schema.yaml \
  --out workspace.rag

# Directory of mixed formats
./target/release/ragc compile \
  --input docs/ \
  --schema schema.yaml \
  --out workspace.rag
```

Output: `workspace.rag` folder containing merkle-dag graph store.

---

## 5. Query Engine

```bash
./target/release/ragc query \
  --workspace workspace.rag \
  "Who employs John Smith?"
```

Returns:

```
Subgraph (3 nodes, 2 edges):
  Node: Person(name="John Smith") [doc#1, p.3, l.45]
  Edge: employs (confidence=0.96, proof_token=sha256(...))
```

---

## 6. Add / Update (Incremental)

```bash
./target/release/ragc update \
  --input docs/new_contracts/ \
  --workspace workspace.rag \
  --out workspace.v2.rag
```

---

## 7. Integration Guides

### 7.1 Python (LangChain)

```bash
pip install rust-rag-py
```

```python
from ragc_py import RustRAG
rag = RustRAG("workspace.rag")
result = rag.query("Who maintains ProductX?")
print(result.answer)
```

### 7.2 HTTP Wrapper

```bash
cargo run --example server -- --workspace workspace.rag
```

Endpoint: `POST /query { "question": "..." }`

Response: `{ "nodes": [...], "edges": [...], "answer": "..." }`

### 7.3 WASM (Browser)

```bash
wasm-pack build --target web
```

Import in JavaScript:

```js
import { query_from_workspace } from './pkg/ragc.js';
const result = await query_from_workspace(workspace_bytes, "query");
document.getElementById("answer").innerText = result.answer;
```

---

## 8. Training the Scorer Model

Small binary (2 MB) that scores candidate edges.

```python
# train_scorer.py
import pandas as pd
from sklearn.ensemble import GradientBoostingClassifier
import sklearn_porter

df = pd.read_csv("labeled_edges.csv")  # label=1 for true edge
clf = GradientBoostingClassifier(n_estimators=50, max_depth=3)
clf.fit(df[["cooc_dist", "pos_score"]], df["label"])
sklearn_porter.export(clf, "domain_scorer.onnx")
```

- Features: co-occurrence distance, POS tag context, regex match score
- Labels: from your seed examples

---

## 9. Running Tests

```bash
cargo test                    # Unit tests
cargo test --test integration # End-to-end
cargo test -- --nocapture     # Inspect proofs
```

---

## 10. CI / CD Pipeline (GitHub Actions)

```yaml
name: Build & Test
on: [push, pull_request]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
    - uses: actions/checkout@v4
    - uses: actions-rs/toolchain@v1
      with:
        toolchain: stable
    - run: cargo test --all
    - run: cargo build --release
    - uses: actions/upload-artifact@v4
      with:
        name: ragc-linux
        path: target/release/ragc
```

---

## 11. Production Checklist

- [ ] Schema validated for domain
- [ ] Scorer trained on ≥ 500 labeled edges
- [ ] `workspace.rag` fits in RAM (< 2 GB recommended)
- [ ] Optional: enable `ragc update` in nightly cron
- [ ] Optional: deploy HTTP wrapper behind API gateway