use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum Node {
    Document {
        id: String,
        url: String,
        title: String,
        domain: String,
        source: Option<String>,
        created_at: i64,
    },
    Chunk {
        id: String,
        text: String,
        position: usize,
        embedding_id: Option<String>,
        parent_document_id: String,
        created_at: i64,
    },
    Concept {
        id: String,
        name: String,
        concept_type: String, // person, tech, idea, etc.
        mentions: Vec<String>, // chunk IDs
        created_at: i64,
    },
    Claim {
        id: String,
        statement: String,
        confidence: f64,
        source_chunk_id: String,
        created_at: i64,
    },
    Note {
        id: String,
        content: String,
        linked_node_id: String,
        file_path: Option<String>,
        created_at: i64,
    },
}

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Node::Document { id, .. } => id,
            Node::Chunk { id, .. } => id,
            Node::Concept { id, .. } => id,
            Node::Claim { id, .. } => id,
            Node::Note { id, .. } => id,
        }
    }

    pub fn node_type(&self) -> &'static str {
        match self {
            Node::Document { .. } => "Document",
            Node::Chunk { .. } => "Chunk",
            Node::Concept { .. } => "Concept",
            Node::Claim { .. } => "Claim",
            Node::Note { .. } => "Note",
        }
    }

    pub fn title(&self) -> Option<&str> {
        match self {
            Node::Document { title, .. } => Some(title),
            Node::Concept { name, .. } => Some(name),
            Node::Claim { statement, .. } => Some(statement),
            Node::Note { content, .. } => Some(content),
            Node::Chunk { .. } => None,
        }
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap()
    }

    pub fn from_json(data: &str) -> anyhow::Result<Self> {
        Ok(serde_json::from_str(data)?)
    }
}

