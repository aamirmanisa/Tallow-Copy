//! RapidOCR Rust integration
//!
//! Pure-Rust OCR pipeline using PaddleOCR models exported to ONNX:
//! 1. Detection (DBNet) — finds text regions
//! 2. Classification — detects 0/180 rotation
//! 3. Recognition (CRNN/SVTR) — reads characters
//!
//! Models downloaded from <https://github.com/RapidAI/RapidOCR/releases>
//! License: Apache 2.0
//!
//! The `ort` crate uses `load-dynamic`, so the ONNX Runtime shared library
//! (`libonnxruntime.so` / `onnxruntime.dll`) must be installed at runtime
//! and discoverable via `LD_LIBRARY_PATH` / `PATH` / `ORT_DYLIB_PATH`.

pub mod classifier;
pub mod detector;
pub mod postprocess;
pub mod recognizer;

use image::DynamicImage;
use std::path::Path;

pub use classifier::AngleClassifier;
pub use detector::TextDetector;
pub use recognizer::TextRecognizer;

/// One OCR result: bounding box + text + confidence.
#[derive(Debug, Clone)]
pub struct OcrLine {
    pub text: String,
    pub confidence: f32,
    pub bbox: BoundingBox,
}

#[derive(Debug, Clone, Copy)]
pub struct BoundingBox {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub x3: f32,
    pub y3: f32,
    pub x4: f32,
    pub y4: f32,
}

impl BoundingBox {
    pub fn top_y(&self) -> f32 {
        self.y1.min(self.y2).min(self.y3).min(self.y4)
    }
    pub fn bottom_y(&self) -> f32 {
        self.y1.max(self.y2).max(self.y3).max(self.y4)
    }
    pub fn center_y(&self) -> f32 {
        (self.top_y() + self.bottom_y()) / 2.0
    }
    pub fn height(&self) -> f32 {
        self.bottom_y() - self.top_y()
    }
    pub fn left_x(&self) -> f32 {
        self.x1.min(self.x2).min(self.x3).min(self.x4)
    }
    pub fn right_x(&self) -> f32 {
        self.x1.max(self.x2).max(self.x3).max(self.x4)
    }
}

/// Full RapidOCR pipeline.
pub struct RapidOcr {
    detector: TextDetector,
    classifier: Option<AngleClassifier>,
    recognizer: TextRecognizer,
}

#[derive(Debug, Clone)]
pub struct RapidOcrConfig {
    pub detector_model: String,
    pub recognizer_model: String,
    pub classifier_model: Option<String>,
    pub char_dict: String,
    pub use_angle_cls: bool,
    pub det_db_thresh: f32,
    pub det_db_box_thresh: f32,
    pub det_db_unclip_ratio: f32,
    pub rec_batch_num: usize,
    pub drop_score: f32,
}

impl Default for RapidOcrConfig {
    fn default() -> Self {
        Self {
            detector_model: "models/en_PP-OCRv4_det_infer.onnx".into(),
            recognizer_model: "models/en_PP-OCRv4_rec_infer.onnx".into(),
            classifier_model: Some("models/ch_ppocr_mobile_v2.0_cls_infer.onnx".into()),
            char_dict: "models/en_dict.txt".into(),
            use_angle_cls: true,
            det_db_thresh: 0.3,
            det_db_box_thresh: 0.6,
            det_db_unclip_ratio: 1.5,
            rec_batch_num: 6,
            drop_score: 0.5,
        }
    }
}

impl RapidOcr {
    pub fn new(config: RapidOcrConfig) -> anyhow::Result<Self> {
        let detector = TextDetector::new(&config.detector_model, &config)?;
        let classifier = if config.use_angle_cls {
            config
                .classifier_model
                .as_deref()
                .map(AngleClassifier::new)
                .transpose()?
        } else {
            None
        };
        let recognizer = TextRecognizer::new(&config.recognizer_model, &config.char_dict, &config)?;

        Ok(Self {
            detector,
            classifier,
            recognizer,
        })
    }

    pub fn from_default_models(models_dir: &Path) -> anyhow::Result<Self> {
        let config = RapidOcrConfig {
            detector_model: models_dir
                .join("en_PP-OCRv4_det_infer.onnx")
                .to_string_lossy()
                .into(),
            recognizer_model: models_dir
                .join("en_PP-OCRv4_rec_infer.onnx")
                .to_string_lossy()
                .into(),
            classifier_model: Some(
                models_dir
                    .join("ch_ppocr_mobile_v2.0_cls_infer.onnx")
                    .to_string_lossy()
                    .into(),
            ),
            char_dict: models_dir.join("en_dict.txt").to_string_lossy().into(),
            ..Default::default()
        };
        Self::new(config)
    }

    /// Run OCR on an image.
    pub fn recognize(&self, image: &DynamicImage) -> anyhow::Result<Vec<OcrLine>> {
        let boxes = self.detector.detect(image)?;
        tracing::debug!("Detected {} text regions", boxes.len());

        let mut results = Vec::with_capacity(boxes.len());
        for bbox in boxes {
            let cropped = crop_perspective(image, &bbox);

            let rotated = if let Some(ref cls) = self.classifier {
                cls.rotate_if_needed(&cropped)?
            } else {
                cropped
            };

            let (text, confidence) = self.recognizer.recognize(&rotated)?;

            if confidence >= 0.5 && !text.trim().is_empty() {
                results.push(OcrLine {
                    text,
                    confidence,
                    bbox,
                });
            }
        }

        // Sort top-to-bottom, left-to-right (natural reading order).
        results.sort_by(|a, b| {
            let y_diff = (a.bbox.center_y() - b.bbox.center_y()).abs();
            if y_diff < a.bbox.height() * 0.5 {
                a.bbox
                    .left_x()
                    .partial_cmp(&b.bbox.left_x())
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                a.bbox
                    .center_y()
                    .partial_cmp(&b.bbox.center_y())
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
        });

        Ok(results)
    }

    pub fn recognize_file(&self, path: &Path) -> anyhow::Result<Vec<OcrLine>> {
        let image = image::open(path)?;
        self.recognize(&image)
    }

    /// Get combined text as single string (for `ReceiptParser`).
    pub fn recognize_to_text(&self, image: &DynamicImage) -> anyhow::Result<(String, f32)> {
        let lines = self.recognize(image)?;
        let avg_conf = if lines.is_empty() {
            0.0
        } else {
            lines.iter().map(|l| l.confidence).sum::<f32>() / lines.len() as f32
        };
        let text = lines
            .into_iter()
            .map(|l| l.text)
            .collect::<Vec<_>>()
            .join("\n");
        Ok((text, avg_conf))
    }
}

fn crop_perspective(image: &DynamicImage, bbox: &BoundingBox) -> DynamicImage {
    // Simple axis-aligned crop. A full perspective warp would use imageproc;
    // for receipts (mostly upright text) AABB crop is fine.
    let img_w = image.width();
    let img_h = image.height();
    let x = bbox.left_x().max(0.0) as u32;
    let y = bbox.top_y().max(0.0) as u32;
    let x = x.min(img_w.saturating_sub(1));
    let y = y.min(img_h.saturating_sub(1));
    let w = ((bbox.right_x() - bbox.left_x()).max(1.0)) as u32;
    let h = (bbox.height().max(1.0)) as u32;
    let w = w.min(img_w - x).max(1);
    let h = h.min(img_h - y).max(1);

    image.crop_imm(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_defaults() {
        let config = RapidOcrConfig::default();
        assert!(config.use_angle_cls);
        assert_eq!(config.det_db_thresh, 0.3);
    }

    #[test]
    fn test_bounding_box_geometry() {
        let bbox = BoundingBox {
            x1: 10.0, y1: 20.0,
            x2: 100.0, y2: 20.0,
            x3: 100.0, y3: 50.0,
            x4: 10.0, y4: 50.0,
        };
        assert_eq!(bbox.top_y(), 20.0);
        assert_eq!(bbox.bottom_y(), 50.0);
        assert_eq!(bbox.height(), 30.0);
        assert_eq!(bbox.left_x(), 10.0);
    }

    #[test]
    #[ignore]
    fn test_load_models() {
        let ocr = RapidOcr::from_default_models(Path::new("./models"));
        assert!(ocr.is_ok());
    }
}
