use rusqlite::{Connection, params, Result as SqliteResult};
use chrono::{DateTime, Utc};
use serde_json::Value;
use crate::storage::paths::db_path;
use crate::storage::paths::ensure_directories;

pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open or create the database connection
    pub fn new() -> anyhow::Result<Self> {
        ensure_directories()?;
        let db_path = db_path();
        let conn = Connection::open(&db_path)?;
        
        let db = Database { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Initialize database schema
    fn init_schema(&self) -> SqliteResult<()> {
        // Nodes table
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS nodes (
                id TEXT PRIMARY KEY,
                type TEXT NOT NULL,
                title TEXT,
                data TEXT NOT NULL,
                created_at INTEGER NOT NULL
            )",
            [],
        )?;

        // Edges table
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS edges (
                id TEXT PRIMARY KEY,
                src TEXT NOT NULL,
                dst TEXT NOT NULL,
                kind TEXT NOT NULL,
                weight REAL,
                data TEXT,
                created_at INTEGER NOT NULL,
                session_id TEXT,
                FOREIGN KEY (src) REFERENCES nodes(id),
                FOREIGN KEY (dst) REFERENCES nodes(id)
            )",
            [],
        )?;

        // Sessions table for undo/regeneration tracking
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                input_data TEXT,
                mode TEXT,
                created_at INTEGER NOT NULL
            )",
            [],
        )?;

        // Indexes for performance
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_nodes_type ON nodes(type)",
            [],
        )?;

        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_edges_src ON edges(src)",
            [],
        )?;

        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_edges_dst ON edges(dst)",
            [],
        )?;

        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_edges_kind ON edges(kind)",
            [],
        )?;

        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_edges_session ON edges(session_id)",
            [],
        )?;

        // Full-text search virtual table
        self.conn.execute(
            "CREATE VIRTUAL TABLE IF NOT EXISTS nodes_fts USING fts5(
                id,
                title,
                content,
                content_rowid=id
            )",
            [],
        )?;

        Ok(())
    }

    /// Get a reference to the connection (for transaction management)
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Insert a node
    pub fn insert_node(
        &self,
        id: &str,
        node_type: &str,
        title: Option<&str>,
        data: &Value,
        created_at: DateTime<Utc>,
    ) -> SqliteResult<()> {
        self.conn.execute(
            "INSERT INTO nodes (id, type, title, data, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                node_type,
                title,
                serde_json::to_string(data).unwrap(),
                created_at.timestamp()
            ],
        )?;

        // Update FTS index
        // Build searchable content from title and data fields
        let fts_title = title.unwrap_or("");
        
        // Extract searchable content from data based on node type
        let fts_content = match node_type {
            "Concept" => {
                // For concepts, include name and description
                let name = data.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let desc = data.get("description").and_then(|v| v.as_str()).unwrap_or("");
                format!("{} {}", name, desc)
            }
            "Claim" => {
                // For claims, include statement
                data.get("statement").and_then(|v| v.as_str()).unwrap_or("").to_string()
            }
            "Chunk" => {
                // For chunks, include text
                data.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string()
            }
            "Document" => {
                // For documents, include title, url, domain
                let url = data.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let domain = data.get("domain").and_then(|v| v.as_str()).unwrap_or("");
                format!("{} {} {}", fts_title, url, domain)
            }
            _ => {
                // For other types, try common fields
                data.get("text")
                    .or_else(|| data.get("content"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            }
        };
        
        // Always insert into FTS, even if title is None (use empty string)
        self.conn.execute(
            "INSERT INTO nodes_fts (id, title, content) VALUES (?1, ?2, ?3)",
            params![id, fts_title, fts_content],
        )?;

        Ok(())
    }

    /// Insert an edge
    pub fn insert_edge(
        &self,
        id: &str,
        src: &str,
        dst: &str,
        kind: &str,
        weight: Option<f64>,
        data: Option<&Value>,
        session_id: Option<&str>,
        created_at: DateTime<Utc>,
    ) -> SqliteResult<()> {
        let data_str = data.map(|v| serde_json::to_string(v).unwrap());
        self.conn.execute(
            "INSERT INTO edges (id, src, dst, kind, weight, data, session_id, created_at) 
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                src,
                dst,
                kind,
                weight,
                data_str,
                session_id,
                created_at.timestamp()
            ],
        )?;
        Ok(())
    }

    /// Insert a session
    pub fn insert_session(
        &self,
        id: &str,
        input_data: &Value,
        mode: &str,
        created_at: DateTime<Utc>,
    ) -> SqliteResult<()> {
        self.conn.execute(
            "INSERT INTO sessions (id, input_data, mode, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                serde_json::to_string(input_data).unwrap(),
                mode,
                created_at.timestamp()
            ],
        )?;
        Ok(())
    }

    /// Get last session ID
    pub fn get_last_session_id(&self) -> SqliteResult<Option<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM sessions ORDER BY created_at DESC LIMIT 1"
        )?;
        let mut rows = stmt.query_map([], |row| Ok(row.get::<_, String>(0)?))?;
        
        if let Some(row) = rows.next() {
            Ok(Some(row?))
        } else {
            Ok(None)
        }
    }

    /// Get edges by session_id
    pub fn get_edges_by_session(&self, session_id: &str) -> SqliteResult<Vec<(String, String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, src, dst FROM edges WHERE session_id = ?1"
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    /// Delete a node by ID
    pub fn delete_node(&self, node_id: &str) -> SqliteResult<()> {
        // Delete from FTS index first
        self.conn.execute(
            "DELETE FROM nodes_fts WHERE id = ?1",
            params![node_id],
        )?;
        
        // Delete the node
        self.conn.execute(
            "DELETE FROM nodes WHERE id = ?1",
            params![node_id],
        )?;
        
        Ok(())
    }

    /// Delete all nodes and edges with a given session_id
    pub fn delete_session(&self, session_id: &str) -> SqliteResult<usize> {
        // Get all edges in this session to find related nodes
        let edges = self.get_edges_by_session(session_id)?;
        let mut node_ids = std::collections::HashSet::new();
        
        for (_, src, dst) in &edges {
            node_ids.insert(src.clone());
            node_ids.insert(dst.clone());
        }

        // Delete edges first (foreign key constraint)
        let edges_deleted = self.conn.execute(
            "DELETE FROM edges WHERE session_id = ?1",
            params![session_id],
        )?;

        // Delete nodes that were created in this session (only if they have no remaining edges)
        for node_id in node_ids {
            // Check if node has any remaining edges
            let remaining_edges = self.conn.query_row::<i32, _, _>(
                "SELECT COUNT(*) FROM edges WHERE src = ?1 OR dst = ?1",
                params![node_id],
                |row| row.get(0),
            ).unwrap_or(0);
            
            if remaining_edges == 0 {
                // Safe to delete - no edges reference it
                let _ = self.delete_node(&node_id);
            }
        }
        
        Ok(edges_deleted)
    }

    /// Get a node by ID
    pub fn get_node_by_id(&self, node_id: &str) -> SqliteResult<Option<(String, String, Option<String>, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, type, title, data FROM nodes WHERE id = ?1"
        )?;
        let mut rows = stmt.query_map(params![node_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        })?;

        if let Some(row) = rows.next() {
            Ok(Some(row?))
        } else {
            Ok(None)
        }
    }

    /// Get nodes by type
    pub fn get_nodes_by_type(&self, node_type: &str) -> SqliteResult<Vec<(String, String, Option<String>, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, type, title, data FROM nodes WHERE type = ?1"
        )?;
        let rows = stmt.query_map(params![node_type], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    /// Get edges from a node
    pub fn get_edges_from(&self, node_id: &str) -> SqliteResult<Vec<(String, String, String, String, Option<f64>, Option<String>)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, src, dst, kind, weight, data FROM edges WHERE src = ?1"
        )?;
        let rows = stmt.query_map(params![node_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    /// Get edges to a node
    pub fn get_edges_to(&self, node_id: &str) -> SqliteResult<Vec<(String, String, String, String, Option<f64>, Option<String>)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, src, dst, kind, weight, data FROM edges WHERE dst = ?1"
        )?;
        let rows = stmt.query_map(params![node_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    /// Search nodes using full-text search
    pub fn search_nodes(&self, query: &str, limit: i32) -> SqliteResult<Vec<(String, String, Option<String>, String)>> {
        // Format query for SQLite FTS5
        // FTS5 requires proper quoting and escaping
        // Wrap query in quotes to search for exact phrase, or use prefix search
        let formatted_query = if query.trim().is_empty() {
            return Ok(vec![]);
        } else {
            // Escape special FTS5 characters and format as phrase or word search
            let escaped = query.trim()
                .replace('"', "\"\"")  // Escape quotes
                .replace('\'', "''");   // Escape single quotes
            
            // Use prefix search: "python*" matches "python", "pythonic", etc.
            // Also try exact match without quotes for single words
            if escaped.split_whitespace().count() == 1 {
                // Single word - use prefix search
                format!("{}*", escaped)
            } else {
                // Multiple words - use phrase search
                format!("\"{}\"", escaped)
            }
        };

        println!("🔍 FTS Query: '{}' -> '{}'", query, formatted_query);

        // Try FTS5 search first
        let mut stmt = self.conn.prepare(
            "SELECT n.id, n.type, n.title, n.data 
             FROM nodes n
             JOIN nodes_fts fts ON n.id = fts.id
             WHERE nodes_fts MATCH ?1
             ORDER BY rank
             LIMIT ?2"
        )?;
        
        let mut results = Vec::new();
        
        // Try the formatted query
        if let Ok(rows) = stmt.query_map(params![&formatted_query, limit], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        }) {
            for row in rows {
                if let Ok(r) = row {
                    results.push(r);
                }
            }
        }
        
        // If no results and it's a single word, also try exact match without prefix
        if results.is_empty() && query.trim().split_whitespace().count() == 1 {
            let exact_query = query.trim();
            if let Ok(mut stmt2) = self.conn.prepare(
                "SELECT n.id, n.type, n.title, n.data 
                 FROM nodes n
                 JOIN nodes_fts fts ON n.id = fts.id
                 WHERE nodes_fts MATCH ?1
                 ORDER BY rank
                 LIMIT ?2"
            ) {
                if let Ok(rows) = stmt2.query_map(params![exact_query, limit], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                    ))
                }) {
                    for row in rows {
                        if let Ok(r) = row {
                            results.push(r);
                        }
                    }
                }
            }
        }
        
        // If still no results, try case-insensitive LIKE search as fallback
        if results.is_empty() {
            let pattern = format!("%{}%", query.trim());
            if let Ok(mut stmt3) = self.conn.prepare(
                "SELECT id, type, title, data 
                 FROM nodes 
                 WHERE title LIKE ?1 COLLATE NOCASE
                    OR data LIKE ?1 COLLATE NOCASE
                 LIMIT ?2"
            ) {
                if let Ok(rows) = stmt3.query_map(params![&pattern, limit], |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                    ))
                }) {
                    for row in rows {
                        if let Ok(r) = row {
                            results.push(r);
                        }
                    }
                }
            }
        }

        println!("🔍 Search '{}' returned {} results", query, results.len());
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn test_database_creation() {
        let db = Database::new().unwrap();
        // Test passes if no panic
    }

    #[test]
    fn test_node_insertion() {
        let db = Database::new().unwrap();
        let now = Utc::now();
        let data = serde_json::json!({"text": "test"});
        
        db.insert_node("test_id", "Document", Some("Test Title"), &data, now).unwrap();
        
        let nodes = db.get_nodes_by_type("Document").unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].0, "test_id");
    }
}

