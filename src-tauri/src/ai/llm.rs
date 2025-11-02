use anyhow::{Result, Context};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// LLM service for offline and online inference
/// Currently uses stub implementation
/// TODO: Integrate llama.cpp for offline mode
pub struct LLMService {
    mode: InferenceMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InferenceMode {
    Offline,
    Online,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LLMMessage {
    pub role: String, // "system", "user", "assistant"
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionCall {
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LLMResponse {
    pub content: String,
    pub function_calls: Vec<FunctionCall>,
}

impl LLMService {
    pub fn new(mode: InferenceMode) -> Self {
        LLMService { mode }
    }

    /// Generate a response from the LLM with function calling support
    pub async fn generate(
        &self,
        messages: Vec<LLMMessage>,
        functions: Option<Vec<FunctionDefinition>>,
    ) -> Result<LLMResponse> {
        match self.mode {
            InferenceMode::Offline => self.generate_offline(messages, functions).await,
            InferenceMode::Online => self.generate_online(messages, functions).await,
        }
    }

    /// Generate response using offline LLM (llama.cpp)
    async fn generate_offline(
        &self,
        messages: Vec<LLMMessage>,
        functions: Option<Vec<FunctionDefinition>>,
    ) -> Result<LLMResponse> {
        // Check if models are actually downloaded
        use crate::models::manager::ModelManager;
        let model_status = ModelManager::check_models()
            .unwrap_or_else(|_| crate::models::manager::ModelStatus {
                all_present: false,
                missing: vec![],
                present: vec![],
            });
        
        // Get the last user message
        let user_message = messages.iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
            .unwrap_or("");

        // Build response based on model availability
        let response = if model_status.all_present && !model_status.present.is_empty() {
            // Models are downloaded, but llama.cpp integration isn't complete yet
            format!("I see you have the models downloaded ({:?}), but llama.cpp integration is still in progress. Currently, offline inference requires additional setup.\n\nFor now, you can:\n1. Switch to Online mode for full AI capabilities\n2. Use the semantic search and query features which work offline\n\nYour knowledge graph is ready to explore!", model_status.present)
        } else if !model_status.present.is_empty() {
            // Some models present but not all
            format!("You have some models downloaded ({:?}), but offline inference requires all models. Missing: {:?}.\n\nPlease download the missing models in Settings, or switch to Online mode.", 
                model_status.present, model_status.missing)
        } else {
            // No models downloaded
            if user_message.is_empty() {
                "I'm ready to help you explore your knowledge graph! To enable full offline AI capabilities, please download the required models in Settings, or switch to Online mode.".to_string()
            } else {
                format!("I understand you're asking: \"{}\". To provide detailed AI responses, please either:\n\n1. Download the required models in Settings (llama-3.1-8b and bge-small-en)\n2. Switch to Online mode (requires API key)\n\nYour knowledge graph search and query features work offline without models!", user_message)
            }
        };

        // In debug/offline mode, try to simulate entity extraction with simple heuristics
        // This helps verify the pipeline works even without real LLM
        let mut function_calls = vec![];
        
        // Only try extraction if functions are provided (indicates we're in extraction mode)
        if let Some(_fns) = functions {
            // Check if we're in entity/claim extraction mode by looking at system message
            let is_extraction_mode = messages.iter().any(|m| {
                m.content.contains("entity") || m.content.contains("concept") || 
                m.content.contains("claim") || m.content.contains("extract")
            });
            
            if is_extraction_mode {
                // Get the actual text to extract from
                // The user message might be formatted as "Extract entities from this text:\n\n{text}"
                // or just the raw text
                let text_to_extract = if user_message.contains("Extract") && user_message.contains("\n\n") {
                    // Extract the text after the prompt
                    user_message.split("\n\n").skip(1).collect::<Vec<_>>().join("\n\n")
                } else {
                    user_message.to_string()
                };
                let text_lower = text_to_extract.to_lowercase();
                
                // Extract potential entities using simple heuristics
                // Look for capitalized words, technical terms, quoted strings
                let words: Vec<&str> = text_to_extract.split_whitespace().collect();
                let mut entities_found = std::collections::HashSet::new();
                
                // Common stop words to skip
                let stop_words = ["The", "This", "That", "These", "Those", "When", "Where", "What", "Why", "How", 
                                 "And", "Or", "But", "For", "With", "From", "Into", "About", "Between"];
                
                // Track if previous word was capitalized (for multi-word entities)
                let mut prev_capitalized = false;
                
                for (i, word) in words.iter().enumerate() {
                    let clean_word = word.trim_matches(|c: char| !c.is_alphanumeric());
                    let is_first_word = i == 0;
                    let is_capitalized = clean_word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
                    
                    // Skip very short words
                    if clean_word.len() < 4 {
                        prev_capitalized = false;
                        continue;
                    }
                    
                    // Skip common stop words
                    if stop_words.contains(&clean_word) {
                        prev_capitalized = false;
                        continue;
                    }
                    
                    // Skip ALL CAPS words (likely acronyms that are too common)
                    if clean_word.chars().all(|c| c.is_uppercase() || c.is_numeric()) && clean_word.len() < 5 {
                        prev_capitalized = false;
                        continue;
                    }
                    
                    // Heuristic 1: Capitalized words that are NOT at sentence start
                    // (sentence-start capitalized words are usually not entities)
                    if is_capitalized && !is_first_word && !prev_capitalized {
                        // Only if it's a proper noun pattern (not just any capitalized word)
                        if clean_word.len() > 4 && !clean_word.chars().all(|c| c.is_uppercase()) {
                            entities_found.insert(clean_word.to_string());
                        }
                    }
                    
                    // Heuristic 2: Technical terms with numbers (e.g., GPT-2, llama-3.1-8b)
                    if clean_word.contains(char::is_numeric) && clean_word.len() > 4 {
                        entities_found.insert(clean_word.to_string());
                    }
                    
                    // Heuristic 3: Quoted strings (but filter common ones)
                    if word.starts_with('"') && word.ends_with('"') && clean_word.len() > 4 {
                        entities_found.insert(clean_word.to_string());
                    }
                    
                    // Track capitalization for next iteration
                    prev_capitalized = is_capitalized;
                }
                
                // Also look for common technical terms in the content
                let tech_terms = ["GPT", "LLM", "API", "JSON", "YAML", "HTTP", "HTTPS", "URL", "HTML", "CSS", 
                                 "JavaScript", "Python", "Rust", "TypeScript", "React", "Node", "SQL", "SQLite",
                                 "tokenization", "embeddings", "vectors", "BPE", "tokenizer"];
                for term in tech_terms {
                    if text_lower.contains(&term.to_lowercase()) {
                        entities_found.insert(term.to_string());
                    }
                }
                
                // Filter out common false positives
                let common_false_positives = [
                    "Extract", "Return", "Results", "Function", "System", "Given", "Text",
                    "Entity", "Claim", "Extraction", "Template", "Message", "Content",
                    "Prompt", "Template", "User", "Assistant", "Role", "String", "Format",
                ];
                
                // Create function calls for entities (limit to 3 per chunk to reduce noise)
                // Fewer entities per chunk, but deduplication will merge duplicates across chunks
                let mut entity_count = 0;
                for entity in entities_found.into_iter() {
                    if entity_count >= 3 {
                        break;
                    }
                    
                    // Skip common false positives
                    if common_false_positives.iter().any(|&fp| entity.eq_ignore_ascii_case(fp)) {
                        continue;
                    }
                    
                    // Skip if entity is too short or looks like a common word
                    if entity.len() < 4 || entity.chars().all(|c| c.is_lowercase()) {
                        continue;
                    }
                    
                    // Normalize entity name (remove extra whitespace, etc.)
                    let normalized_entity = entity.trim();
                    if normalized_entity.is_empty() {
                        continue;
                    }
                    
                    function_calls.push(FunctionCall {
                        name: "create_node".to_string(),
                        arguments: json!({
                            "type": "Concept",
                            "data": {
                                "name": normalized_entity,
                                "description": format!("Extracted concept: {}", normalized_entity)
                            }
                        }),
                    });
                    entity_count += 1;
                }
                
                // Extract claims (statements with indicators) - be more selective
                let claim_indicators = ["is", "are", "was", "were", "has", "have", "means", "refers", "represents", "indicates", "causes", "enables"];
                if claim_indicators.iter().any(|ind| text_lower.contains(ind)) {
                    // Extract sentences containing claim indicators, but be selective
                    let sentences: Vec<&str> = text_to_extract.split(|c| c == '.' || c == '!' || c == '?').collect();
                    let mut claim_count = 0;
                    
                    for sentence in sentences.iter() {
                        if claim_count >= 1 {
                            break; // Only extract 1 claim per chunk in stub mode
                        }
                        
                        let sentence_trimmed = sentence.trim();
                        
                        // More strict filtering: must be substantial, not too long, and contain a claim indicator
                        if sentence_trimmed.len() > 40 && sentence_trimmed.len() < 180 {
                            let sentence_lower = sentence_trimmed.to_lowercase();
                            
                            // Must contain a claim indicator
                            if claim_indicators.iter().any(|ind| sentence_lower.contains(ind)) {
                                // Skip if it's just a question or too vague
                                if !sentence_trimmed.starts_with("Why") && 
                                   !sentence_trimmed.starts_with("What") &&
                                   !sentence_trimmed.starts_with("How") &&
                                   sentence_trimmed.chars().filter(|c| c.is_alphanumeric()).count() > 20 {
                                    
                                    function_calls.push(FunctionCall {
                                        name: "create_node".to_string(),
                                        arguments: json!({
                                            "type": "Claim",
                                            "data": {
                                                "statement": sentence_trimmed,
                                                "source_chunk_id": "" // Will be filled by extractor
                                            }
                                        }),
                                    });
                                    claim_count += 1;
                                }
                            }
                        }
                    }
                }
                
                println!("   🤖 Stub LLM extracted {} entities and {} claims", 
                    function_calls.iter().filter(|fc| {
                        fc.arguments.get("type").and_then(|v| v.as_str()) == Some("Concept")
                    }).count(),
                    function_calls.iter().filter(|fc| {
                        fc.arguments.get("type").and_then(|v| v.as_str()) == Some("Claim")
                    }).count()
                );
            }
        }

        Ok(LLMResponse {
            content: response,
            function_calls,
        })
    }

    /// Generate response using online API
    async fn generate_online(
        &self,
        messages: Vec<LLMMessage>,
        functions: Option<Vec<FunctionDefinition>>,
    ) -> Result<LLMResponse> {
        // Get API credentials from keychain
        use crate::storage::keychain::KeychainStorage;
        use crate::storage::preferences::Preferences;
        
        let api_key = KeychainStorage::get_api_key("openai")
            .context("Failed to get API key")?
            .ok_or_else(|| anyhow::anyhow!("API key not configured"))?;
        
               // Get base URL and model name from preferences
               let prefs = Preferences::load();
               let base_url = prefs.api_base_url
                   .unwrap_or_else(|| "https://api.openai.com/v1".to_string());
               let model_name = prefs.model_name
                   .unwrap_or_else(|| "gpt-4".to_string());
               
               let client = crate::ai::online::OnlineAPIClient::new(base_url, api_key, model_name);
               client.chat_completion(messages, functions).await
    }

    /// Stream response (for real-time updates)
    pub async fn generate_stream(
        &self,
        messages: Vec<LLMMessage>,
        functions: Option<Vec<FunctionDefinition>>,
    ) -> Result<tokio::sync::mpsc::Receiver<String>> {
        // TODO: Implement streaming
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        let response = self.generate(messages, functions).await?;
        let _ = tx.send(response.content).await;
        Ok(rx)
    }
}

/// Function definition for LLM function calling
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionDefinition {
    pub name: String,
    pub description: String,
    pub parameters: Value, // JSON Schema
}

/// Prompt templates for different tasks
pub struct PromptTemplates;

impl PromptTemplates {
    /// Template for entity extraction
    pub fn entity_extraction_prompt(text: &str) -> Vec<LLMMessage> {
        vec![
            LLMMessage {
                role: "system".to_string(),
                content: "You are an entity extraction system. Extract named entities (people, organizations, technologies, concepts) from the given text. Return results as function calls.".to_string(),
            },
            LLMMessage {
                role: "user".to_string(),
                content: format!("Extract entities from this text:\n\n{}", text),
            },
        ]
    }

    /// Template for claim extraction
    pub fn claim_extraction_prompt(text: &str) -> Vec<LLMMessage> {
        vec![
            LLMMessage {
                role: "system".to_string(),
                content: "You are a claim extraction system. Extract factual claims and statements from the given text. Return results as function calls.".to_string(),
            },
            LLMMessage {
                role: "user".to_string(),
                content: format!("Extract claims from this text:\n\n{}", text),
            },
        ]
    }

    /// Template for document-level theme extraction
    pub fn theme_extraction_prompt(title: &str, text: &str) -> Vec<LLMMessage> {
        // Truncate text if too long (approximately 10K tokens = ~40K chars)
        let max_chars = 40000;
        let truncated_text = if text.len() > max_chars {
            format!("{}...\n\n[Text truncated - original length: {} characters]", 
                &text[..max_chars], text.len())
        } else {
            text.to_string()
        };

        vec![
            LLMMessage {
                role: "system".to_string(),
                content: "You are a theme extraction system. Analyze the document and identify 3-5 main themes, topics, or high-level concepts that represent the core subject matter. Focus on broad, general topics rather than specific details. For example, for an article about 'Building a GPT Tokenizer', extract themes like 'GPT', 'Tokenizers', 'LLMs' rather than granular technical terms. Return results as function calls.".to_string(),
            },
            LLMMessage {
                role: "user".to_string(),
                content: format!("Extract the main themes from this document:\n\nTitle: {}\n\nContent:\n{}", title, truncated_text),
            },
        ]
    }

    /// Template for relationship identification
    pub fn relationship_prompt(source_text: &str, target_text: &str) -> Vec<LLMMessage> {
        vec![
            LLMMessage {
                role: "system".to_string(),
                content: "You are a relationship identification system. Identify relationships between two pieces of text. Return results as function calls.".to_string(),
            },
            LLMMessage {
                role: "user".to_string(),
                content: format!(
                    "Identify relationships between these texts:\n\nSource: {}\n\nTarget: {}",
                    source_text, target_text
                ),
            },
        ]
    }

    /// Template for query answering
    pub fn query_prompt(query: &str, context: &str) -> Vec<LLMMessage> {
        vec![
            LLMMessage {
                role: "system".to_string(),
                content: "You are a knowledge graph assistant. Answer questions based on the provided context. You can create new nodes and edges to represent your reasoning.".to_string(),
            },
            LLMMessage {
                role: "user".to_string(),
                content: format!("Context:\n{}\n\nQuestion: {}", context, query),
            },
        ]
    }
}

/// Function definitions for graph operations
pub struct GraphFunctions;

impl GraphFunctions {
    pub fn get_function_definitions() -> Vec<FunctionDefinition> {
        vec![
            FunctionDefinition {
                name: "create_node".to_string(),
                description: "Create a new node in the knowledge graph".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "type": {
                            "type": "string",
                            "enum": ["Document", "Chunk", "Concept", "Claim", "Note"]
                        },
                        "data": {
                            "type": "object",
                            "description": "Node-specific data"
                        }
                    },
                    "required": ["type", "data"]
                }),
            },
            FunctionDefinition {
                name: "create_edge".to_string(),
                description: "Create a new edge (relationship) between two nodes".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "src": {"type": "string"},
                        "dst": {"type": "string"},
                        "kind": {
                            "type": "string",
                            "enum": ["SIMILAR", "MENTIONS", "SUPPORTS", "REFUTES", "DERIVED_FROM", "ANNOTATES"]
                        },
                        "weight": {"type": "number"},
                        "data": {"type": "object"}
                    },
                    "required": ["src", "dst", "kind"]
                }),
            },
            FunctionDefinition {
                name: "summarize_node".to_string(),
                description: "Generate a summary for a node".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "node_id": {"type": "string"},
                        "summary": {"type": "string"}
                    },
                    "required": ["node_id", "summary"]
                }),
            },
            FunctionDefinition {
                name: "annotate_node".to_string(),
                description: "Add an annotation or note to a node".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "node_id": {"type": "string"},
                        "note": {"type": "string"}
                    },
                    "required": ["node_id", "note"]
                }),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_llm_service() {
        let service = LLMService::new(InferenceMode::Offline);
        let messages = vec![LLMMessage {
            role: "user".to_string(),
            content: "Test".to_string(),
        }];
        let response = service.generate(messages, None).await.unwrap();
        assert!(!response.content.is_empty());
    }
}

