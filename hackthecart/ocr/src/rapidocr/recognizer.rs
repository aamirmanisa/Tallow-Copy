//! CRNN/SVTR text recognizer with greedy CTC decoding.
//!
//! Input: line-image resized to (3, 48, W), W proportional to aspect,
//! clamped to [32, 320] and rounded up to a multiple of 16. Normalized
//! to [-1, 1].
//!
//! Output: `[1, T, num_classes]` log-softmax-ish logits. Index 0 is the
//! CTC blank. Greedy decode = argmax per timestep, drop blanks, collapse
//! consecutive repeats.

use super::RapidOcrConfig;
use image::{DynamicImage, GenericImageView};
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

pub struct TextRecognizer {
    session: Mutex<Session>,
    char_dict: Vec<String>,
}

impl TextRecognizer {
    pub fn new(
        model_path: &str,
        char_dict_path: &str,
        _config: &RapidOcrConfig,
    ) -> anyhow::Result<Self> {
        if !Path::new(model_path).exists() {
            anyhow::bail!("recognizer model not found at {}", model_path);
        }
        let session = Session::builder()?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .commit_from_file(model_path)?;

        let dict_content = fs::read_to_string(char_dict_path)
            .map_err(|e| anyhow::anyhow!("Failed to read char dict {}: {}", char_dict_path, e))?;
        let mut char_dict: Vec<String> = vec!["blank".into()]; // CTC blank at index 0
        char_dict.extend(dict_content.lines().map(String::from));
        char_dict.push(" ".into());

        Ok(Self {
            session: Mutex::new(session),
            char_dict,
        })
    }

    /// Run text recognition on a cropped line image.
    pub fn recognize(&self, image: &DynamicImage) -> anyhow::Result<(String, f32)> {
        let target_h: u32 = 48;
        let (iw, ih) = image.dimensions();
        if iw == 0 || ih == 0 {
            return Ok((String::new(), 0.0));
        }
        let aspect = iw as f32 / ih as f32;
        let mut target_w = (target_h as f32 * aspect) as u32;
        target_w = target_w.clamp(32, 320);
        target_w = ((target_w + 15) / 16) * 16;

        let resized = image
            .resize_exact(target_w, target_h, image::imageops::FilterType::Triangle)
            .to_rgb8();

        let h = target_h as usize;
        let w = target_w as usize;
        let mut data = vec![0f32; 3 * h * w];
        let plane = h * w;
        for y in 0..h {
            for x in 0..w {
                let p = resized.get_pixel(x as u32, y as u32);
                let idx = y * w + x;
                for c in 0..3 {
                    data[c * plane + idx] = (p[c] as f32 / 255.0 - 0.5) / 0.5;
                }
            }
        }
        let shape: Vec<i64> = vec![1, 3, h as i64, w as i64];
        let input = Tensor::from_array((shape, data))?;

        let mut session = self
            .session
            .lock()
            .map_err(|e| anyhow::anyhow!("recognizer mutex poisoned: {e}"))?;
        let outputs = session.run(ort::inputs![input])?;
        let (out_shape, out_data) = outputs[0].try_extract_tensor::<f32>()?;

        // Expected [1, T, C].
        if out_shape.len() != 3 {
            return Ok((String::new(), 0.0));
        }
        let t_steps = out_shape[1] as usize;
        let num_classes = out_shape[2] as usize;
        if t_steps * num_classes > out_data.len() {
            return Ok((String::new(), 0.0));
        }

        // Greedy CTC decode.
        let mut text = String::new();
        let mut conf_sum = 0.0f32;
        let mut conf_count = 0u32;
        let mut last_idx = 0usize;
        for t in 0..t_steps {
            let off = t * num_classes;
            let mut max_idx = 0usize;
            let mut max_val = f32::NEG_INFINITY;
            for c in 0..num_classes {
                let v = out_data[off + c];
                if v > max_val {
                    max_val = v;
                    max_idx = c;
                }
            }
            if max_idx != 0 && max_idx != last_idx {
                if let Some(ch) = self.char_dict.get(max_idx) {
                    text.push_str(ch);
                    conf_sum += max_val;
                    conf_count += 1;
                }
            }
            last_idx = max_idx;
        }
        let avg_conf = if conf_count > 0 {
            conf_sum / conf_count as f32
        } else {
            0.0
        };
        Ok((text, avg_conf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore] // requires downloaded ONNX model + dict
    fn test_recognize_blank() {
        let cfg = RapidOcrConfig::default();
        let rec = TextRecognizer::new(
            "models/en_PP-OCRv4_rec_infer.onnx",
            "models/en_dict.txt",
            &cfg,
        )
        .unwrap();
        let image = image::DynamicImage::new_rgb8(160, 48);
        let (_text, _conf) = rec.recognize(&image).unwrap();
    }
}
