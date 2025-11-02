use crate::ai::{LLMService, InferenceMode, PromptTemplates, GraphFunctions, FunctionExecutor};
use crate::storage::db::Database;
use crate::models::{Node, Edge, EdgeKind};
use chrono::Utc;
use uuid::Uuid;
use anyhow::Result;

/// Extract entities and claims from text using LLM
pub struct EntityExtractor {
    llm: LLMService,
    executor: FunctionExecutor,
    mode: InferenceMode,
}

impl EntityExtractor {
    pub fn new(mode: InferenceMode) -> Result<Self> {
        let executor = FunctionExecutor::new(Database::new()?);
        Ok(EntityExtractor {
            llm: LLMService::new(mode),
            executor,
            mode,
        })
    }

    /// Extract entities from a chunk of text
    pub async fn extract_entities(&self, chunk_id: &str, text: &str) -> Result<Vec<String>> {
        let messages = PromptTemplates::entity_extraction_prompt(text);
        let functions = Some(GraphFunctions::get_function_definitions());

        let response = self.llm.generate(messages, functions).await?;
        
        let mut created_concept_ids = Vec::new();

        // Execute function calls to create Concept nodes
        for function_call in response.function_calls {
            if function_call.name == "create_node" {
                if let Ok(result) = self.executor.execute(&function_call) {
                    if let Some(node_id) = result.get("node_id").and_then(|v| v.as_str()) {
                        // Check if this concept was already added (handles reused concepts)
                        if !created_concept_ids.contains(&node_id.to_string()) {
                            created_concept_ids.push(node_id.to_string());

                            // Check if edge already exists (avoid duplicate edges)
                            let db = Database::new()?;
                            let existing_edges = db.get_edges_from(chunk_id)
                                .unwrap_or_default();
                            
                            let edge_exists = existing_edges.iter()
                                .any(|(_, _, dst, kind, _, _)| dst == node_id && kind == "MENTIONS");
                            
                            if !edge_exists {
                                // Create MENTIONS edge from chunk to concept
                                let edge_id = Uuid::new_v4().to_string();
                                db.insert_edge(
                                    &edge_id,
                                    chunk_id,
                                    node_id,
                                    "MENTIONS",
                                    Some(0.8), // Default confidence
                                    None,
                                    None,
                                    Utc::now(),
                                )?;
                            } else {
                                println!("   ⊘ Edge already exists: {} -> {}", chunk_id, node_id);
                            }
                        } else {
                            // Concept already processed for this chunk
                            println!("   ⊘ Concept already linked: {}", node_id);
                        }
                    }
                }
            }
        }

        Ok(created_concept_ids)
    }

    /// Extract claims from a chunk of text
    pub async fn extract_claims(&self, chunk_id: &str, text: &str) -> Result<Vec<String>> {
        let messages = PromptTemplates::claim_extraction_prompt(text);
        let functions = Some(GraphFunctions::get_function_definitions());

        let response = self.llm.generate(messages, functions).await?;
        
        let mut created_claim_ids = Vec::new();

        // Execute function calls to create Claim nodes
        for mut function_call in response.function_calls {
            if function_call.name == "create_node" {
                // Ensure the node data includes source_chunk_id
                if let Some(data) = function_call.arguments.get_mut("data") {
                    if let Some(obj) = data.as_object_mut() {
                        obj.insert("source_chunk_id".to_string(), serde_json::json!(chunk_id));
                    }
                }

                if let Ok(result) = self.executor.execute(&function_call) {
                    if let Some(node_id) = result.get("node_id").and_then(|v| v.as_str()) {
                        created_claim_ids.push(node_id.to_string());

                        // Create DERIVED_FROM edge from claim to chunk
                        let edge_id = Uuid::new_v4().to_string();
                        let db = Database::new()?;
                        db.insert_edge(
                            &edge_id,
                            node_id,
                            chunk_id,
                            "DERIVED_FROM",
                            Some(0.9), // High confidence - claim comes from chunk
                            None,
                            None,
                            Utc::now(),
                        )?;
                    }
                }
            }
        }

        Ok(created_claim_ids)
    }

    /// Extract both entities and claims from a chunk
    pub async fn extract_all(&self, chunk_id: &str, text: &str) -> Result<(Vec<String>, Vec<String>)> {
        let entities = self.extract_entities(chunk_id, text).await?;
        let claims = self.extract_claims(chunk_id, text).await?;
        Ok((entities, claims))
    }

    /// Extract main themes from a document (document-level extraction)
    /// Only works in Online mode. Returns empty vector in Offline mode.
    pub async fn extract_document_themes(&self, doc_id: &str, title: &str, full_text: &str) -> Result<Vec<String>> {
        // Only support online mode for now
        match self.mode {
            InferenceMode::Offline => {
                println!("   ℹ️  Theme extraction (offline mode): Coming soon");
                return Ok(vec![]);
            }
            InferenceMode::Online => {
                // Proceed with online extraction
            }
        }

        let messages = crate::ai::PromptTemplates::theme_extraction_prompt(title, full_text);
        let functions = Some(crate::ai::GraphFunctions::get_function_definitions());

        let response = self.llm.generate(messages, functions).await?;
        
        let mut created_theme_ids = Vec::new();

        // Execute function calls to create Theme Concept nodes
        for function_call in response.function_calls {
            if function_call.name == "create_node" {
                if let Ok(result) = self.executor.execute(&function_call) {
                    if let Some(node_id) = result.get("node_id").and_then(|v| v.as_str()) {
                        // Check if this concept was already added
                        if !created_theme_ids.contains(&node_id.to_string()) {
                            created_theme_ids.push(node_id.to_string());

                            // Create HAS_THEME edge from document to theme concept
                            let edge_id = Uuid::new_v4().to_string();
                            let db = Database::new()?;
                            
                            // Check if edge already exists
                            let existing_edges = db.get_edges_from(doc_id)
                                .unwrap_or_default();
                            
                            let edge_exists = existing_edges.iter()
                                .any(|(_, _, dst, kind, _, _)| dst == node_id && kind == "HAS_THEME");
                            
                            if !edge_exists {
                                db.insert_edge(
                                    &edge_id,
                                    doc_id,
                                    node_id,
                                    "HAS_THEME",
                                    Some(1.0), // High confidence - themes are core to document
                                    Some(&serde_json::json!({
                                        "source": "document_theme_extraction",
                                        "is_theme": true
                                    })),
                                    None,
                                    Utc::now(),
                                )?;
                            }
                        }
                    }
                }
            }
        }

        println!("   ✓ Extracted {} document themes", created_theme_ids.len());
        Ok(created_theme_ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore] // Requires LLM
    async fn test_extract_entities() {
        let extractor = EntityExtractor::new(InferenceMode::Offline).unwrap();
        let result = extractor.extract_entities("test_chunk", "Apple Inc. is a technology company founded by Steve Jobs.").await;
        assert!(result.is_ok());
    }
}

