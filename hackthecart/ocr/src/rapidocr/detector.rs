//! DBNet text detector.
//!
//! Loads an ONNX detection model via `ort` and runs full DBNet
//! postprocessing: probability map -> threshold -> contours ->
//! axis-aligned boxes -> unclip -> rescale to original image.
//!
//! ORT 2.0-rc.10 notes:
//! - `Session::run` requires `&mut self`, so we wrap the session in a
//!   `Mutex` to keep `detect(&self, ...)` ergonomic.
//! - `inputs![tensor]` returns a fixed-size array of `SessionInputValue`s.
//! - `try_extract_tensor::<f32>()` returns `(&Shape, &[f32])`.
//! - `Shape` derefs to `&[i64]`.

use super::{BoundingBox, RapidOcrConfig};
use image::{DynamicImage, GenericImageView};
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use std::path::Path;
use std::sync::Mutex;

pub struct TextDetector {
    session: Mutex<Session>,
    thresh: f32,
    box_thresh: f32,
    unclip_ratio: f32,
}

impl TextDetector {
    pub fn new(model_path: &str, config: &RapidOcrConfig) -> anyhow::Result<Self> {
        if !Path::new(model_path).exists() {
            anyhow::bail!("detector model not found at {}", model_path);
        }
        let session = Session::builder()?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(model_path)?;

        Ok(Self {
            session: Mutex::new(session),
            thresh: config.det_db_thresh,
            box_thresh: config.det_db_box_thresh,
            unclip_ratio: config.det_db_unclip_ratio,
        })
    }

    /// Detect text regions via DBNet.
    pub fn detect(&self, image: &DynamicImage) -> anyhow::Result<Vec<BoundingBox>> {
        let (orig_w, orig_h) = image.dimensions();

        // 1. Resize so max side <= 960 and both sides are multiples of 32.
        let max_side = orig_w.max(orig_h) as f32;
        let scale = if max_side > 960.0 { 960.0 / max_side } else { 1.0 };
        let mut net_w = ((orig_w as f32 * scale) as u32).max(32);
        let mut net_h = ((orig_h as f32 * scale) as u32).max(32);
        net_w = ((net_w + 31) / 32) * 32;
        net_h = ((net_h + 31) / 32) * 32;

        let resized = image
            .resize_exact(net_w, net_h, image::imageops::FilterType::Triangle)
            .to_rgb8();

        // 2. NCHW float tensor with ImageNet mean/std normalization.
        // mean = [0.485, 0.456, 0.406], std = [0.229, 0.224, 0.225]
        let mean = [0.485f32, 0.456, 0.406];
        let std = [0.229f32, 0.224, 0.225];
        let nh = net_h as usize;
        let nw = net_w as usize;
        let mut data = vec![0f32; 3 * nh * nw];
        let plane = nh * nw;
        for y in 0..nh {
            for x in 0..nw {
                let p = resized.get_pixel(x as u32, y as u32);
                let idx = y * nw + x;
                for c in 0..3 {
                    data[c * plane + idx] = ((p[c] as f32 / 255.0) - mean[c]) / std[c];
                }
            }
        }
        let shape: Vec<i64> = vec![1, 3, nh as i64, nw as i64];
        let input = Tensor::from_array((shape, data))?;

        // 3. Run inference.
        let mut session = self
            .session
            .lock()
            .map_err(|e| anyhow::anyhow!("detector mutex poisoned: {e}"))?;
        let outputs = session.run(ort::inputs![input])?;
        let (out_shape, out_data) = outputs[0].try_extract_tensor::<f32>()?;

        // Output is [1, 1, H, W]; collapse to [H, W].
        if out_shape.len() < 2 {
            return Ok(vec![]);
        }
        let oh = out_shape[out_shape.len() - 2] as usize;
        let ow = out_shape[out_shape.len() - 1] as usize;
        if oh * ow > out_data.len() {
            return Ok(vec![]);
        }
        let prob_map = &out_data[..oh * ow];

        // 4. Postprocess.
        Ok(self.postprocess(prob_map, ow, oh, orig_w, orig_h))
    }

    fn postprocess(
        &self,
        prob_map: &[f32],
        net_w: usize,
        net_h: usize,
        orig_w: u32,
        orig_h: u32,
    ) -> Vec<BoundingBox> {
        // Threshold to binary.
        let binary: Vec<u8> = prob_map
            .iter()
            .map(|&p| if p > self.thresh { 255u8 } else { 0u8 })
            .collect();

        let gray = match image::GrayImage::from_raw(net_w as u32, net_h as u32, binary) {
            Some(g) => g,
            None => return vec![],
        };

        let contours = imageproc::contours::find_contours::<u32>(&gray);

        let scale_x = orig_w as f32 / net_w as f32;
        let scale_y = orig_h as f32 / net_h as f32;

        let mut boxes = Vec::new();
        for contour in &contours {
            if contour.points.len() < 4 {
                continue;
            }
            let mut min_x = u32::MAX;
            let mut min_y = u32::MAX;
            let mut max_x = 0u32;
            let mut max_y = 0u32;
            for pt in &contour.points {
                min_x = min_x.min(pt.x);
                min_y = min_y.min(pt.y);
                max_x = max_x.max(pt.x);
                max_y = max_y.max(pt.y);
            }
            if max_x.saturating_sub(min_x) < 3 || max_y.saturating_sub(min_y) < 3 {
                continue;
            }
            // Area filter (>10 px).
            let area = (max_x - min_x) as u32 * (max_y - min_y) as u32;
            if area < 10 {
                continue;
            }

            // Box score: mean prob inside the AABB.
            let mut total = 0.0f32;
            let mut count = 0u32;
            let y_end = max_y.min(net_h as u32 - 1);
            let x_end = max_x.min(net_w as u32 - 1);
            for y in min_y..=y_end {
                for x in min_x..=x_end {
                    total += prob_map[(y as usize) * net_w + x as usize];
                    count += 1;
                }
            }
            let box_score = if count > 0 { total / count as f32 } else { 0.0 };
            if box_score < self.box_thresh {
                continue;
            }

            // Unclip: expand outward.
            let width = (max_x - min_x) as f32;
            let height = (max_y - min_y) as f32;
            let expand = (self.unclip_ratio - 1.0) / 2.0;
            let dx = width * expand;
            let dy = height * expand;
            let new_min_x = ((min_x as f32) - dx).max(0.0);
            let new_min_y = ((min_y as f32) - dy).max(0.0);
            let new_max_x = ((max_x as f32) + dx).min(net_w as f32 - 1.0);
            let new_max_y = ((max_y as f32) + dy).min(net_h as f32 - 1.0);

            boxes.push(BoundingBox {
                x1: new_min_x * scale_x,
                y1: new_min_y * scale_y,
                x2: new_max_x * scale_x,
                y2: new_min_y * scale_y,
                x3: new_max_x * scale_x,
                y3: new_max_y * scale_y,
                x4: new_min_x * scale_x,
                y4: new_max_y * scale_y,
            });
        }
        boxes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore] // requires downloaded ONNX model
    fn test_detection_on_sample() {
        let config = RapidOcrConfig::default();
        let detector =
            TextDetector::new("models/en_PP-OCRv4_det_infer.onnx", &config).unwrap();
        let image = image::open("tests/fixtures/sample_receipt.jpg").unwrap();
        let boxes = detector.detect(&image).unwrap();
        assert!(!boxes.is_empty(), "Should detect at least one text region");
    }
}
