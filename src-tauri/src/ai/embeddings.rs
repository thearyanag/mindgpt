use anyhow::Result;
use std::path::PathBuf;
use crate::storage::paths::models_dir;

/// Embedding service for generating vector embeddings
/// Currently uses a stub implementation for development
/// TODO: Integrate actual ONNX Runtime with bge-small-en model
pub struct EmbeddingService {
    model_path: PathBuf,
}

impl EmbeddingService {
    /// Initialize embedding service with bge-small-en model
    /// Model will be loaded from ~/Library/Application Support/MindWeave/models/
    pub fn new() -> Result<Self> {
        let model_path = models_dir().join("bge-small-en.onnx");
        
        // TODO: Load actual ONNX model once model download is implemented
        // The model should produce 384-dimensional vectors
        
        Ok(EmbeddingService {
            model_path,
        })
    }

    /// Generate embedding for a single text
    /// Returns a 384-dimensional vector
    /// TODO: Implement actual ONNX inference
    pub fn embed(&self, _text: &str) -> Result<Vec<f32>> {
        // Stub implementation - returns deterministic hash-based embedding
        // In production, this would:
        // 1. Load ONNX model if not already loaded
        // 2. Tokenize the input text
        // 3. Create input tensor
        // 4. Run inference through ONNX Runtime
        // 5. Extract and normalize output vector
        
        // For now, use the stub service
        let stub = StubEmbeddingService::new();
        stub.embed(_text)
    }

    /// Generate embeddings for multiple texts (batch processing)
    pub fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let stub = StubEmbeddingService::new();
        stub.embed_batch(texts)
    }

    /// Get embedding dimension (384 for bge-small-en)
    pub fn dimension(&self) -> usize {
        384
    }
}

/// Stub implementation for development
/// Uses hash-based deterministic embeddings for testing
pub struct StubEmbeddingService;

impl StubEmbeddingService {
    pub fn new() -> Self {
        StubEmbeddingService
    }

    /// Generate a simple hash-based embedding for testing
    /// This is NOT a real embedding, just for development
    pub fn embed(&self, text: &str) -> Result<Vec<f32>> {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let hash = hasher.finish();
        
        // Create a deterministic 384-dim vector from hash
        let mut embedding = vec![0.0; 384];
        for i in 0..384 {
            let mut h = DefaultHasher::new();
            (hash, i).hash(&mut h);
            embedding[i] = ((h.finish() % 20000) as f32 - 10000.0) / 10000.0;
        }
        
        // Normalize
        let norm: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for val in &mut embedding {
                *val /= norm;
            }
        }
        
        Ok(embedding)
    }

    pub fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        texts.iter()
            .map(|text| self.embed(text))
            .collect()
    }

    pub fn dimension(&self) -> usize {
        384
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stub_embedding() {
        let service = StubEmbeddingService::new();
        let embedding = service.embed("test text").unwrap();
        assert_eq!(embedding.len(), 384);
        
        // Check normalization
        let norm: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 0.01 || norm < 0.01); // Should be normalized or zero
        
        // Check determinism
        let embedding2 = service.embed("test text").unwrap();
        assert_eq!(embedding, embedding2);
    }

    #[test]
    fn test_different_texts_produce_different_embeddings() {
        let service = StubEmbeddingService::new();
        let emb1 = service.embed("text one").unwrap();
        let emb2 = service.embed("text two").unwrap();
        
        // Should be different (very unlikely to collide)
        assert_ne!(emb1, emb2);
    }
}
