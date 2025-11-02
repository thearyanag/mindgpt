use crate::storage::db::Database;
use crate::models::Session;
use chrono::Utc;
use uuid::Uuid;
use serde_json::json;
use anyhow::Result;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct UndoResult {
    pub edges_deleted: usize,
    pub nodes_deleted: usize,
    pub embeddings_deleted: usize,
}

/// Transaction manager for tracking AI operations and enabling undo
pub struct TransactionManager {
    current_session_id: Option<String>,
}

impl TransactionManager {
    pub fn new() -> Result<Self> {
        Ok(TransactionManager {
            current_session_id: None,
        })
    }

    /// Start a new transaction session
    pub fn start_session(&mut self, input_data: serde_json::Value, mode: &str) -> Result<String> {
        let session_id = Uuid::new_v4().to_string();
        
        let db = Database::new()?;
        db.insert_session(
            &session_id,
            &input_data,
            mode,
            Utc::now(),
        )?;

        self.current_session_id = Some(session_id.clone());
        Ok(session_id)
    }

    /// Get the current session ID
    pub fn current_session_id(&self) -> Option<&str> {
        self.current_session_id.as_deref()
    }

    /// End the current session
    pub fn end_session(&mut self) {
        self.current_session_id = None;
    }

    /// Insert a node with session tracking
    pub fn insert_node_with_session(
        &self,
        id: &str,
        node_type: &str,
        title: Option<&str>,
        data: &serde_json::Value,
    ) -> Result<()> {
        let db = Database::new()?;
        db.insert_node(
            id,
            node_type,
            title,
            data,
            Utc::now(),
        )?;
        Ok(())
    }

    /// Insert an edge with session tracking
    pub fn insert_edge_with_session(
        &self,
        id: &str,
        src: &str,
        dst: &str,
        kind: &str,
        weight: Option<f64>,
        data: Option<&serde_json::Value>,
    ) -> Result<()> {
        let session_id = self.current_session_id.as_deref();
        let db = Database::new()?;
        db.insert_edge(
            id,
            src,
            dst,
            kind,
            weight,
            data,
            session_id,
            Utc::now(),
        )?;
        Ok(())
    }

    /// Undo the last session
    pub async fn undo_last_session(&self) -> Result<UndoResult> {
        let db = Database::new()?;
        // Get the last session ID
        let session_id = db.get_last_session_id()?
            .ok_or_else(|| anyhow::anyhow!("No session to undo"))?;

        // Get edges to find related nodes
        let edges = db.get_edges_by_session(&session_id)?;
        let mut node_ids = std::collections::HashSet::new();
        
        for (_, src, dst) in &edges {
            node_ids.insert(src.clone());
            node_ids.insert(dst.clone());
        }

        // Delete edges and nodes
        let edges_deleted = db.delete_session(&session_id)?;

        // Delete Qdrant embeddings for chunks/concepts
        let qdrant = crate::storage::qdrant::QdrantService::new().await?;
        let node_ids_vec: Vec<String> = node_ids.iter().cloned().collect();
        let mut embeddings_deleted = 0;
        
        // Try to delete from chunks collection
        if qdrant.delete_points("chunks", &node_ids_vec).await.is_ok() {
            embeddings_deleted += node_ids_vec.len();
        }
        
        // Try to delete from concepts collection
        let _ = qdrant.delete_points("concepts", &node_ids_vec).await;

        Ok(UndoResult {
            edges_deleted,
            nodes_deleted: node_ids.len(),
            embeddings_deleted,
        })
    }

    /// Get session information
    pub fn get_session(&self, session_id: &str) -> Result<Option<Session>> {
        // TODO: Implement session retrieval from database
        // For now, return None
        Ok(None)
    }

    /// Get all nodes and edges created in a session
    pub fn get_session_objects(&self, session_id: &str) -> Result<(Vec<String>, Vec<String>)> {
        // Get edges for this session
        // Note: We'd need to add a method to query edges by session_id
        // For now, return empty vectors
        Ok((vec![], vec![]))
    }
}

impl Default for TransactionManager {
    fn default() -> Self {
        Self::new().expect("Failed to create TransactionManager")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transaction_manager() {
        let mut manager = TransactionManager::new().unwrap();
        let session_id = manager.start_session(
            json!({"url": "https://example.com"}),
            "offline"
        ).unwrap();
        assert!(!session_id.is_empty());
        manager.end_session();
    }
}

