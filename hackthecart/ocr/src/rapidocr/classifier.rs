//! Text-line orientation classifier (0° vs 180°).
//!
//! Two-class CNN: input is a 192x48 RGB crop normalized to [-1, 1].
//! Output is `[1, 2]` softmax-like logits — argmax 1 means upside down.

use image::DynamicImage;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use std::path::Path;
use std::sync::Mutex;

pub struct AngleClassifier {
    session: Mutex<Session>,
}

impl AngleClassifier {
    pub fn new(model_path: &str) -> anyhow::Result<Self> {
        if !Path::new(model_path).exists() {
            anyhow::bail!("classifier model not found at {}", model_path);
        }
        let session = Session::builder()?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(model_path)?;
        Ok(Self {
            session: Mutex::new(session),
        })
    }

    /// Rotate the image 180° if the classifier says it's upside-down.
    pub fn rotate_if_needed(&self, image: &DynamicImage) -> anyhow::Result<DynamicImage> {
        const W: usize = 192;
        const H: usize = 48;

        let resized = image
            .resize_exact(W as u32, H as u32, image::imageops::FilterType::Triangle)
            .to_rgb8();

        let mut data = vec![0f32; 3 * H * W];
        let plane = H * W;
        for y in 0..H {
            for x in 0..W {
                let p = resized.get_pixel(x as u32, y as u32);
                let idx = y * W + x;
                for c in 0..3 {
                    // Normalize to [-1, 1].
                    data[c * plane + idx] = (p[c] as f32 / 255.0 - 0.5) / 0.5;
                }
            }
        }
        let shape: Vec<i64> = vec![1, 3, H as i64, W as i64];
        let input = Tensor::from_array((shape, data))?;

        let mut session = self
            .session
            .lock()
            .map_err(|e| anyhow::anyhow!("classifier mutex poisoned: {e}"))?;
        let outputs = session.run(ort::inputs![input])?;
        let (_shape, probs) = outputs[0].try_extract_tensor::<f32>()?;

        if probs.len() >= 2 && probs[1] > probs[0] {
            Ok(image.rotate180())
        } else {
            Ok(image.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore] // requires downloaded ONNX model
    fn test_classifier_passthrough() {
        let cls = AngleClassifier::new("models/ch_ppocr_mobile_v2.0_cls_infer.onnx").unwrap();
        let image = image::DynamicImage::new_rgb8(200, 50);
        let _out = cls.rotate_if_needed(&image).unwrap();
    }
}
