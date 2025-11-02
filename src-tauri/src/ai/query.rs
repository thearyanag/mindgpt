use crate::storage::qdrant::QdrantService;
use crate::storage::db::Database;
use crate::ai::embeddings::StubEmbeddingService;
use anyhow::Result;
use std::collections::{HashMap, HashSet};

/// Query engine for semantic search and graph expansion
pub struct QueryEngine {
    embedding_service: StubEmbeddingService,
}

impl QueryEngine {
    pub async fn new() -> Result<Self> {
        let embedding_service = StubEmbeddingService::new();

        Ok(QueryEngine {
            embedding_service,
        })
    }

    /// Query the graph: embed query, search Qdrant, rerank, and expand subgraph
    pub async fn query_graph(
        &self,
        query: &str,
        top_k: usize,
        hops: u32,
    ) -> Result<QueryResult> {
        // 1. Embed the query
        let query_embedding = self.embedding_service.embed(query)?;

        // 2. Search Qdrant for similar chunks (top 100)
        let qdrant = QdrantService::new().await?;
        let similar_chunks = qdrant
            .search("chunks", query_embedding, 100, Some(0.5))
            .await?;

        // 3. Rerank top candidates (simplified - would use cross-encoder in production)
        let reranked: Vec<_> = similar_chunks
            .into_iter()
            .take(top_k.min(20)) // Top 20 after reranking
            .collect();

        // 4. Extract node IDs from search results
        let mut node_ids = HashSet::new();
        for point in &reranked {
            if let Some(payload) = &point.payload {
                if let Some(chunk_id) = payload.get("chunk_id").and_then(|v| v.as_str()) {
                    node_ids.insert(chunk_id.to_string());
                }
            }
        }

        // 5. Expand k-hop neighborhood
        let db = Database::new()?;
        let mut expanded_nodes = node_ids.clone();
        let mut current_hop_nodes = node_ids;

        for _ in 0..hops {
            let mut next_hop_nodes = HashSet::new();
            
            for node_id in &current_hop_nodes {
                // Get edges from this node
                if let Ok(edges_from) = db.get_edges_from(node_id) {
                    for (_, _, dst, _, _, _) in edges_from {
                        if !expanded_nodes.contains(&dst) {
                            expanded_nodes.insert(dst.clone());
                            next_hop_nodes.insert(dst);
                        }
                    }
                }

                // Get edges to this node
                if let Ok(edges_to) = db.get_edges_to(node_id) {
                    for (_, src, _, _, _, _) in edges_to {
                        if !expanded_nodes.contains(&src) {
                            expanded_nodes.insert(src.clone());
                            next_hop_nodes.insert(src);
                        }
                    }
                }
            }

            current_hop_nodes = next_hop_nodes;
            if current_hop_nodes.is_empty() {
                break;
            }
        }

        // 6. Retrieve full node and edge data for the subgraph
        let mut nodes = Vec::new();
        let mut edges = Vec::new();

        for node_id in &expanded_nodes {
            // Get node by ID (simplified - would need a get_node_by_id method)
            let all_nodes = db.get_nodes_by_type("Document")?;
            for (id, node_type, title, data) in all_nodes {
                if id == *node_id {
                    nodes.push((id, node_type, title, data));
                    break;
                }
            }

            // Get edges
            if let Ok(edges_from) = db.get_edges_from(node_id) {
                for (id, src, dst, kind, weight, data) in edges_from {
                    if expanded_nodes.contains(&dst) {
                        edges.push((id, src, dst, kind, weight, data));
                    }
                }
            }
        }

        // Build context string for LLM
        let context = self.build_context(&nodes, &edges);

        Ok(QueryResult {
            nodes: expanded_nodes.into_iter().collect(),
            context,
            top_chunks: reranked.len(),
        })
    }

    /// Build context string from nodes and edges for LLM
    fn build_context(&self, nodes: &[(String, String, Option<String>, String)], edges: &[(String, String, String, String, Option<f64>, Option<String>)]) -> String {
        let mut context_parts = Vec::new();

        // Add node summaries
        for (id, node_type, title, data) in nodes {
            if let Ok(json_data) = serde_json::from_str::<serde_json::Value>(data) {
                let summary = match node_type.as_str() {
                    "Chunk" => {
                        json_data.get("text")
                            .and_then(|v| v.as_str())
                            .map(|t| format!("Chunk {}: {}", id, &t[..t.len().min(200)]))
                    }
                    "Concept" => {
                        json_data.get("name")
                            .and_then(|v| v.as_str())
                            .map(|n| format!("Concept: {}", n))
                    }
                    "Document" => {
                        title.as_ref().map(|t| format!("Document: {}", t))
                    }
                    _ => None,
                };

                if let Some(s) = summary {
                    context_parts.push(s);
                }
            }
        }

        // Add edge information
        for (_, src, dst, kind, weight, _) in edges {
            let weight_str = weight.map(|w| format!(" ({:.2})", w)).unwrap_or_default();
            context_parts.push(format!("{} --[{}]--> {}{}", src, kind, dst, weight_str));
        }

        context_parts.join("\n")
    }
}

#[derive(Debug)]
pub struct QueryResult {
    pub nodes: Vec<String>,
    pub context: String,
    pub top_chunks: usize,
}

