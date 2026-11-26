# ONNX ML Integration Design

## Overview

Phase 2 introduces ONNX Runtime integration for compile-time entity and relation extraction. This provides more accurate pattern matching using transformer models.

## Architecture

```
┌─────────────────┐
│  INPUT DOCS     │
└─────────────────┘
         │
         ▼
┌─────────────────┐     ┌─────────────────┐
│ Pattern Match   │───▶│ ONNX NER Model  │
│ (Baseline)      │     │ (Optional)      │
└─────────────────┘     └─────────────────┘
         │                       │
         └───────────┬───────────┘
                     ▼
           ┌─────────────────┐
           │ Entity/Relation │
           │   Extraction    │
           └─────────────────┘
                     │
                     ▼
           ┌─────────────────┐
           │   .rustc/.bin   │
           │   Binary File   │
           └─────────────────┘
```

## ONNX Integration Points

### 1. Named Entity Recognition (NER)
- Model: BERT-base or DistilBERT fine-tuned on entity extraction
- Purpose: Identify entity mentions in text (Person, Organization, etc.)
- Output: Entity spans with type labels

### 2. Property Extraction
- Model: Sequence-to-sequence or span classification
- Purpose: Extract key-value pairs from text
- Output: Property values for entities

### 3. Relation Classification
- Model: Relation classification head on top of entity embeddings
- Purpose: Determine relationship types between entities
- Output: Relation labels for entity pairs

## Usage

### With ONNX (recommended for production)
```toml
[dependencies]
ragc = { version = "0.1", features = ["onnx"] }
```

```rust
use ragc::{compile_with_ml, MlConfig};

let config = MlConfig {
    ner_model_path: Some(PathBuf::from("models/bert-base-ner.onnx")),
    enable_ner: true,
    ..Default::default()
};

compile_with_ml(input, schema, output, &config)?;
```

### Without ONNX (pattern matching only)
```toml
[dependencies]
ragc = "0.1"
```

```rust
use ragc::compile;

// Uses pattern matching only
compile(input, schema, output)?;
```

## Model Recommendations

### NER Models
- `dslim/bert-base-NER` - Standard BERT NER model
- `dbmdz/bert-large-cased-finetuned-conll03-english` - CoNLL-2003 NER
- `Jean-Baptiste/camembert-ner-with-dialoc` - French NER
- Quantized versions for reduced size: `*quantized` variants

### Custom Training
Train on domain-specific data using Hugging Face Transformers:
```python
from transformers import AutoModelForTokenClassification, AutoTokenizer

model = AutoModelForTokenClassification.from_pretrained("dslim/bert-base-NER")
tokenizer = AutoTokenizer.from_pretrained("dslim/bert-base-NER")

# Fine-tune on your data
# Then export to ONNX
torch.onnx.export(model, ...)
```

## Performance Considerations

| Feature | Pattern Match | ONNX NER |
|---------|---------------|----------|
| Speed | Fast | ~50-100ms/text |
| Accuracy | ~70% | ~90% |
| Model Size | 0KB | 100-500MB |
| Memory | ~10MB | ~500MB-1GB |

## Build Environment Setup

### Windows (MSVC)
1. Install Visual Studio Build Tools
2. `cargo build --features onnx`

### Linux
1. `cargo build --features onnx` (downloads prebuilt binaries)

### macOS
1. `cargo build --features onnx`

## Troubleshooting

### "Failed to download ONNX Runtime"
Set environment variable:
```bash
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
cargo build --features onnx --no-default-features
```

### "Model file not found"
Ensure the model file exists and is a valid ONNX file:
```bash
# Verify model
python -c "import onnx; onnx.checker.check_model('model.onnx')"
```

## Future Work

1. Tokenizer integration (huggingface tokenizers)
2. GPU acceleration support
3. Streaming NER for large documents
4. Batch processing for multiple documents