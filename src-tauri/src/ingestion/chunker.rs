use anyhow::Result;

pub struct TextChunker {
    chunk_size: usize,
    overlap: usize,
}

#[derive(Debug, Clone)]
pub struct Chunk {
    pub text: String,
    pub position: usize,
    pub token_count: usize,
}

impl TextChunker {
    /// Create a new chunker with default settings (~800 tokens per chunk)
    /// For now, uses character-based approximation (4 chars ≈ 1 token)
    pub fn new() -> Self {
        TextChunker {
            chunk_size: 3200, // ~800 tokens * 4 chars/token
            overlap: 400,      // ~100 tokens * 4 chars/token
        }
    }

    /// Chunk text into semantic segments
    /// TODO: Replace with proper tokenizer-based chunking
    pub fn chunk_text(&self, text: &str) -> Result<Vec<Chunk>> {
        let char_count = text.chars().count();

        if char_count <= self.chunk_size {
            // Text fits in a single chunk
            return Ok(vec![Chunk {
                text: text.to_string(),
                position: 0,
                token_count: char_count / 4, // Approximate
            }]);
        }

        // Split into overlapping chunks
        let mut chunks = Vec::new();
        let mut start = 0;
        let mut position = 0;
        let chars: Vec<char> = text.chars().collect();

        while start < char_count {
            let end = (start + self.chunk_size).min(char_count);
            
            // Extract chunk text
            let chunk_text: String = chars[start..end].iter().collect();

            chunks.push(Chunk {
                text: chunk_text,
                position,
                token_count: (end - start) / 4, // Approximate
            });

            // Move start position with overlap
            start += self.chunk_size - self.overlap;
            position += 1;

            // Prevent infinite loop
            if start >= char_count {
                break;
            }
        }

        Ok(chunks)
    }

    /// Get approximate token count for a text
    pub fn count_tokens(&self, text: &str) -> Result<usize> {
        // Approximate: 4 characters ≈ 1 token
        Ok(text.chars().count() / 4)
    }
}

impl Default for TextChunker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunking() {
        let chunker = TextChunker::new();
        let text = "This is a test. ".repeat(100);
        let chunks = chunker.chunk_text(&text).unwrap();
        assert!(!chunks.is_empty());
        assert!(chunks.len() > 1 || text.len() <= chunker.chunk_size);
    }
}
