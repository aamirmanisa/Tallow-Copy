# hackthecart-ocr

Receipt parser for HackTheCart, plus an in-process pure-Rust OCR pipeline
(`RapidOcr`) using PaddleOCR ONNX models.

## Scope

Two layers:

1. **`ReceiptParser`** — turns OCR'd text into structured `ParsedReceipt`
   records. Pure-Rust, no ML deps. Always available.
2. **`RapidOcr`** — runs PP-OCRv4 detection + classification + recognition
   ONNX models in-process via the `ort` crate (ONNX Runtime). Produces
   raw text from a `DynamicImage`. Used by the API server's receipt
   upload handler.

## Setup for `RapidOcr`

### 1. ONNX Runtime shared library

The `ort` crate is built with `load-dynamic`, so it loads
`libonnxruntime.so` (Linux), `libonnxruntime.dylib` (macOS), or
`onnxruntime.dll` (Windows) at runtime.

- **Linux**: `apt install libonnxruntime` or download a release from
  <https://github.com/microsoft/onnxruntime/releases> and put it on
  `LD_LIBRARY_PATH`.
- **macOS**: `brew install onnxruntime`.
- **Windows**: download `onnxruntime-win-x64-*.zip` and put `onnxruntime.dll`
  on `PATH`, or set `ORT_DYLIB_PATH` to its absolute path.

### 2. Download models

```bash
./scripts/download_models.sh        # Linux / macOS
./scripts/download_models.ps1       # Windows
```

This drops PP-OCRv4 detection, recognition, classification, and the
English char dict into `./models/`.

### 3. Set the models dir

The HackTheCart API server reads `HACKTHECART_OCR_MODELS_DIR` (default
`/opt/hackthecart/models`).

```bash
export HACKTHECART_OCR_MODELS_DIR=/path/to/hackthecart/ocr/models
```

## Usage

```rust
use hackthecart_ocr::{RapidOcr, ReceiptParser};
use std::path::Path;

let ocr = RapidOcr::from_default_models(Path::new("./models"))?;
let image = image::open("receipt.jpg")?;
let (raw_text, confidence) = ocr.recognize_to_text(&image)?;
let parsed = ReceiptParser::from_text(&raw_text);
println!("{:#?}", parsed);
```

## Status

The detector ONNX session loads cleanly, but the DBNet **postprocessing**
(probability map -> contours -> min-area rects -> polygon offset) is
not yet implemented and `TextDetector::detect` currently returns an
empty box list. The skeleton + classifier + recognizer compile and are
ready to plug real postprocessing into. See the TODO in
`src/rapidocr/detector.rs`.

## License

PaddleOCR / RapidOCR models are Apache 2.0.

## Suggested OCR pipelines

### Donut (recommended for receipts)

[Donut](https://github.com/clovaai/donut) is a transformer-based
document-understanding model that handles receipts well out of the box.
Run it via a small Python service (FastAPI + transformers) and POST
images to it; feed the returned text to `ReceiptParser::from_text`.

A future iteration can integrate Donut directly via
[Candle](https://github.com/huggingface/candle) once the ONNX export
stabilizes for the receipt-finetuned checkpoint.

### Tesseract fallback

For cheap deployments or local development, use
[`tesseract-rs`](https://crates.io/crates/tesseract-rs) (or shell out
to the `tesseract` binary). Quality is lower than Donut on creased /
crumpled receipts, but it's free and fully offline.

```rust
use hackthecart_ocr::ReceiptParser;

let text = run_ocr(&image_bytes)?; // your OCR step
let receipt = ReceiptParser::from_text(&text);
println!("{:#?}", receipt);
```

## Modules

- `lib.rs` – generic parser, price/totals extraction
- `stores.rs` – per-chain parsers (HEB, Walmart, Kroger, Target, Costco)
- `validator.rs` – cross-checks receipts vs scraped prices, emits drift reports
