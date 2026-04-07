//! Text embeddings using Candle + BGE-small-en-v1.5.
//!
//! Downloads the model from HuggingFace Hub on first use, caches the
//! tokenizer, and produces 384-dim L2-normalized vectors via mean pooling.

use anyhow::{anyhow, Result};
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config, HiddenAct, DTYPE};
use hf_hub::{api::sync::Api, Repo, RepoType};
use tokenizers::Tokenizer;

const MODEL_ID: &str = "BAAI/bge-small-en-v1.5";
const EMBED_DIM: usize = 384;

/// BGE-small-en-v1.5 text embedder.
pub struct BgeEmbedder {
    model: BertModel,
    tokenizer: Tokenizer,
    device: Device,
}

impl BgeEmbedder {
    /// Loads the model and tokenizer, downloading from HuggingFace Hub if
    /// not already cached.
    pub fn new() -> Result<Self> {
        let device = Device::Cpu;
        let api = Api::new()?;
        let repo = api.repo(Repo::new(MODEL_ID.to_string(), RepoType::Model));

        let config_path = repo.get("config.json")?;
        let tokenizer_path = repo.get("tokenizer.json")?;
        let weights_path = repo
            .get("model.safetensors")
            .or_else(|_| repo.get("pytorch_model.bin"))?;

        let config_str = std::fs::read_to_string(&config_path)?;
        let mut config: Config = serde_json::from_str(&config_str)?;
        config.hidden_act = HiddenAct::GeluApproximate;

        let tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| anyhow!("tokenizer load failed: {e}"))?;

        let vb = unsafe {
            VarBuilder::from_mmaped_safetensors(&[weights_path], DTYPE, &device)?
        };
        let model = BertModel::load(vb, &config)?;

        Ok(Self {
            model,
            tokenizer,
            device,
        })
    }

    /// Embeds a single string into a 384-dim L2-normalized vector.
    pub fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let mut out = self.embed_batch(&[text.to_string()])?;
        out.pop()
            .ok_or_else(|| anyhow!("empty embedding result"))
    }

    /// Embeds a batch of strings. Each output vector is mean-pooled over
    /// token embeddings and L2-normalized.
    pub fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(vec![]);
        }

        let mut tokenizer = self.tokenizer.clone();
        let pad_id = tokenizer
            .get_padding()
            .map(|p| p.pad_id)
            .unwrap_or(0);
        if tokenizer.get_padding().is_none() {
            let _ = tokenizer.with_padding(Some(tokenizers::PaddingParams::default()));
        }

        let encodings = tokenizer
            .encode_batch(texts.to_vec(), true)
            .map_err(|e| anyhow!("tokenize failed: {e}"))?;

        let max_len = encodings.iter().map(|e| e.get_ids().len()).max().unwrap_or(0);
        let batch = encodings.len();

        let mut ids_buf = Vec::with_capacity(batch * max_len);
        let mut mask_buf = Vec::with_capacity(batch * max_len);
        for enc in &encodings {
            let ids = enc.get_ids();
            let mask = enc.get_attention_mask();
            for i in 0..max_len {
                if i < ids.len() {
                    ids_buf.push(ids[i]);
                    mask_buf.push(mask[i]);
                } else {
                    ids_buf.push(pad_id);
                    mask_buf.push(0u32);
                }
            }
        }

        let input_ids = Tensor::from_vec(ids_buf, (batch, max_len), &self.device)?;
        let attention_mask =
            Tensor::from_vec(mask_buf, (batch, max_len), &self.device)?;
        let token_type_ids = input_ids.zeros_like()?;

        let hidden = self
            .model
            .forward(&input_ids, &token_type_ids, Some(&attention_mask))?;

        // Mean pooling over the token axis, weighted by attention mask.
        let mask_f = attention_mask.to_dtype(DType::F32)?;
        let mask_expanded = mask_f.unsqueeze(2)?.broadcast_as(hidden.shape())?;
        let summed = (hidden * &mask_expanded)?.sum(1)?;
        let counts = mask_f.sum(1)?.unsqueeze(1)?;
        let pooled = summed.broadcast_div(&counts)?;

        // L2 normalize.
        let norm = pooled.sqr()?.sum_keepdim(1)?.sqrt()?;
        let normalized = pooled.broadcast_div(&norm)?;

        let result: Vec<Vec<f32>> = normalized.to_vec2::<f32>()?;
        Ok(result)
    }

    /// The fixed embedding dimension produced by this model (384).
    pub const fn dim() -> usize {
        EMBED_DIM
    }
}
