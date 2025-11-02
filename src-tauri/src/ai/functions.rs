use crate::models::{Node, Edge, EdgeKind};
use crate::storage::db::Database;
use serde_json::{Value, json};
use uuid::Uuid;
use chrono::Utc;
use anyhow::Result;

/// Execute a function call from the LLM
pub struct FunctionExecutor;

impl FunctionExecutor {
    pub fn new(_db: Database) -> Self {
        FunctionExecutor
    }

    /// Execute a function call
    pub fn execute(&self, function_call: &crate::ai::llm::FunctionCall) -> Result<Value> {
        match function_call.name.as_str() {
            "create_node" => self.create_node(&function_call.arguments),
            "create_edge" => self.create_edge(&function_call.arguments),
            "summarize_node" => self.summarize_node(&function_call.arguments),
            "annotate_node" => self.annotate_node(&function_call.arguments),
            _ => Err(anyhow::anyhow!("Unknown function: {}", function_call.name)),
        }
    }

    /// Create a new node
    fn create_node(&self, args: &Value) -> Result<Value> {
        let db = Database::new()?;
        let node_type = args.get("type")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'type' field"))?;

        let data = args.get("data")
            .ok_or_else(|| anyhow::anyhow!("Missing 'data' field"))?;

        // For Concepts, check if one with the same name already exists
        if node_type == "Concept" {
            if let Some(concept_name) = data.get("name").and_then(|v| v.as_str()) {
                // Normalize the name for comparison (lowercase, trimmed)
                let normalized_name = concept_name.trim().to_lowercase();
                
                // Search for existing concepts
                if let Ok(existing_concepts) = db.get_nodes_by_type("Concept") {
                    for (existing_id, _, existing_title, existing_data) in existing_concepts {
                        // Check title (name)
                        if let Some(title) = existing_title {
                            if title.trim().to_lowercase() == normalized_name {
                                println!("   ✓ Reusing existing concept: {} ({})", concept_name, existing_id);
                                return Ok(json!({
                                    "success": true,
                                    "node_id": existing_id,
                                    "reused": true
                                }));
                            }
                        }
                        
                        // Also check data field
                        if let Ok(existing_json) = serde_json::from_str::<Value>(&existing_data) {
                            if let Some(existing_name) = existing_json.get("name").and_then(|v| v.as_str()) {
                                if existing_name.trim().to_lowercase() == normalized_name {
                                    println!("   ✓ Reusing existing concept: {} ({})", concept_name, existing_id);
                                    return Ok(json!({
                                        "success": true,
                                        "node_id": existing_id,
                                        "reused": true
                                    }));
                                }
                            }
                        }
                    }
                }
            }
        }

        let node_id = Uuid::new_v4().to_string();
        let title = match node_type {
            "Concept" => data.get("name").and_then(|v| v.as_str()),
            "Claim" => data.get("statement").and_then(|v| v.as_str()),
            "Note" => data.get("content").and_then(|v| v.as_str()),
            _ => None,
        };

        // Create node based on type
        let node = match node_type {
            "Concept" => {
                Node::Concept {
                    id: node_id.clone(),
                    name: data.get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown")
                        .to_string(),
                    concept_type: data.get("concept_type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown")
                        .to_string(),
                    mentions: vec![],
                    created_at: Utc::now().timestamp(),
                }
            }
            "Claim" => {
                Node::Claim {
                    id: node_id.clone(),
                    statement: data.get("statement")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    confidence: data.get("confidence")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.5),
                    source_chunk_id: data.get("source_chunk_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    created_at: Utc::now().timestamp(),
                }
            }
            "Note" => {
                Node::Note {
                    id: node_id.clone(),
                    content: data.get("content")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    linked_node_id: data.get("linked_node_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    file_path: None,
                    created_at: Utc::now().timestamp(),
                }
            }
            _ => {
                return Err(anyhow::anyhow!("Unsupported node type: {}", node_type));
            }
        };

        // Insert into database
        db.insert_node(
            &node_id,
            node_type,
            title,
            &node.to_json(),
            Utc::now(),
        )?;

        Ok(json!({
            "success": true,
            "node_id": node_id
        }))
    }

    /// Create a new edge
    fn create_edge(&self, args: &Value) -> Result<Value> {
        let db = Database::new()?;
        let src = args.get("src")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'src' field"))?;

        let dst = args.get("dst")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'dst' field"))?;

        let kind_str = args.get("kind")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'kind' field"))?;

        let kind = match kind_str {
            "SIMILAR" => EdgeKind::Similar,
            "MENTIONS" => EdgeKind::Mentions,
            "SUPPORTS" => EdgeKind::Supports,
            "REFUTES" => EdgeKind::Refutes,
            "DERIVED_FROM" => EdgeKind::DerivedFrom,
            "ANNOTATES" => EdgeKind::Annotates,
            "HAS_THEME" => EdgeKind::HasTheme,
            _ => return Err(anyhow::anyhow!("Invalid edge kind: {}", kind_str)),
        };

        let weight = args.get("weight").and_then(|v| v.as_f64());
        let data = args.get("data").cloned();

        let edge_id = Uuid::new_v4().to_string();
        let edge = Edge {
            id: edge_id.clone(),
            src: src.to_string(),
            dst: dst.to_string(),
            kind,
            weight,
            data,
            created_at: Utc::now().timestamp(),
            session_id: None,
        };

        // Insert into database
        db.insert_edge(
            &edge_id,
            src,
            dst,
            kind_str,
            weight,
            edge.data.as_ref(),
            None,
            Utc::now(),
        )?;

        Ok(json!({
            "success": true,
            "edge_id": edge_id
        }))
    }

    /// Summarize a node
    fn summarize_node(&self, args: &Value) -> Result<Value> {
        let node_id = args.get("node_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'node_id' field"))?;

        let summary = args.get("summary")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'summary' field"))?;

        // TODO: Store summary in node metadata or create a Note node
        // For now, just return success
        Ok(json!({
            "success": true,
            "node_id": node_id,
            "summary": summary
        }))
    }

    /// Annotate a node
    fn annotate_node(&self, args: &Value) -> Result<Value> {
        let db = Database::new()?;
        let node_id = args.get("node_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'node_id' field"))?;

        let note_content = args.get("note")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("Missing 'note' field"))?;

        // Create a Note node linked to the target node
        let note_id = Uuid::new_v4().to_string();
        let note = Node::Note {
            id: note_id.clone(),
            content: note_content.to_string(),
            linked_node_id: node_id.to_string(),
            file_path: None,
            created_at: Utc::now().timestamp(),
        };

        db.insert_node(
            &note_id,
            "Note",
            Some(note_content),
            &note.to_json(),
            Utc::now(),
        )?;

        // Create ANNOTATES edge
        let edge_id = Uuid::new_v4().to_string();
        db.insert_edge(
            &edge_id,
            &note_id,
            node_id,
            "ANNOTATES",
            Some(1.0),
            None,
            None,
            Utc::now(),
        )?;

        Ok(json!({
            "success": true,
            "note_id": note_id
        }))
    }
}

