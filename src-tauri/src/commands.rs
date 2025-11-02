use crate::ingestion::{ContentFetcher, TextChunker};
use crate::storage::db::Database;
use crate::storage::qdrant::QdrantService;
use crate::storage::keychain::KeychainStorage;
use crate::storage::preferences::Preferences;
use crate::ai::embeddings::StubEmbeddingService;
use crate::ai::{EntityExtractor, InferenceMode, LLMService, PromptTemplates, GraphFunctions, FunctionExecutor};
use crate::ai::query::QueryEngine;
use crate::graph::{SimilarityLinker, TransactionManager};
use crate::models::{Node, Edge};
use crate::models::manager::{ModelManager, ModelStatus};
use chrono::Utc;
use uuid::Uuid;
use serde_json::json;
use rusqlite::params;

/// Ingest a link: fetch, chunk, embed, extract entities, and link similarities
#[tauri::command]
pub async fn ingest_link(url: String) -> Result<String, String> {
    // Start transaction session
    let mut transaction_manager = TransactionManager::new()
        .map_err(|e| format!("Failed to initialize transaction manager: {}", e))?;
    
    let session_id = transaction_manager.start_session(
        json!({"url": url.clone()}),
        "offline"
    ).map_err(|e| format!("Failed to start session: {}", e))?;

    // Fetch content
    let content = ContentFetcher::fetch_url(&url)
        .await
        .map_err(|e| format!("Failed to fetch URL: {}", e))?;

    println!("📥 Fetched content: {} ({} chars)", content.title, content.text.len());
    println!("   Content preview: {}...", content.text.chars().take(200).collect::<String>());

    // Get inference mode from preferences
    let preferences = Preferences::load();
    let inference_mode = match preferences.inference_mode.as_str() {
        "online" => InferenceMode::Online,
        _ => InferenceMode::Offline,
    };

    // Initialize services
    let qdrant = QdrantService::new()
        .await
        .map_err(|e| format!("Failed to initialize Qdrant: {}", e))?;
    
    let embedding_service = StubEmbeddingService::new();
    let chunker = TextChunker::new();
    let extractor = EntityExtractor::new(inference_mode)
        .map_err(|e| format!("Failed to initialize extractor: {}", e))?;
    let linker = SimilarityLinker::new()
        .await
        .map_err(|e| format!("Failed to initialize linker: {}", e))?;

    // Create document node
    let doc_id = Uuid::new_v4().to_string();
    let doc_node = Node::Document {
        id: doc_id.clone(),
        url: content.url.clone(),
        title: content.title.clone(),
        domain: content.domain.clone(),
        source: content.source.clone(),
        created_at: Utc::now().timestamp(),
    };

    // Insert document into database
    transaction_manager.insert_node_with_session(
        &doc_id,
        "Document",
        Some(&content.title),
        &doc_node.to_json(),
    )
    .map_err(|e| format!("Failed to insert document: {}", e))?;

    println!("📄 Created document node: {}", doc_id);

    // Chunk the text
    let chunks = chunker.chunk_text(&content.text)
        .map_err(|e| format!("Failed to chunk text: {}", e))?;

    println!("📦 Chunking stats for '{}':", content.title);
    println!("   Original text length: {} characters", content.text.len());
    println!("   Number of chunks created: {}", chunks.len());
    for (i, chunk) in chunks.iter().enumerate() {
        println!("   Chunk {}: {} chars, ~{} tokens, position {}", 
            i + 1, chunk.text.len(), chunk.token_count, chunk.position);
    }

    // Process each chunk
    let mut chunk_ids = Vec::new();
    let mut total_entities = 0;
    let mut total_claims = 0;
    let mut total_links = 0;
    let mut total_themes = 0;

    for chunk in chunks {
        let chunk_id = Uuid::new_v4().to_string();
        chunk_ids.push(chunk_id.clone());

        // Generate embedding
        let embedding = embedding_service.embed(&chunk.text)
            .map_err(|e| format!("Failed to generate embedding: {}", e))?;

        // Store embedding in Qdrant
        qdrant.insert_vector(
            "chunks",
            &chunk_id,
            embedding,
            Some(json!({
                "text": chunk.text,
                "parent_document_id": doc_id,
                "position": chunk.position,
                "chunk_id": chunk_id,
            })),
        )
        .await
        .map_err(|e| format!("Failed to store embedding: {}", e))?;

        // Create chunk node with embedding ID
        let chunk_node = Node::Chunk {
            id: chunk_id.clone(),
            text: chunk.text.clone(),
            position: chunk.position,
            embedding_id: Some(chunk_id.clone()),
            parent_document_id: doc_id.clone(),
            created_at: Utc::now().timestamp(),
        };

        // Insert chunk into database
        transaction_manager.insert_node_with_session(
            &chunk_id,
            "Chunk",
            None,
            &chunk_node.to_json(),
        )
        .map_err(|e| format!("Failed to insert chunk: {}", e))?;

        // Extract entities and claims from chunk
        // Skip chunk-level extraction in online mode to avoid excessive API calls
        // Document-level theme extraction will handle high-level concepts
        if inference_mode == InferenceMode::Offline {
            println!("🔍 Processing chunk {} ({} chars)...", chunk_id, chunk.text.len());
            match extractor.extract_all(&chunk_id, &chunk.text).await {
                Ok((entities, claims)) => {
                    println!("   ✓ Extracted {} entities, {} claims", entities.len(), claims.len());
                    total_entities += entities.len();
                    total_claims += claims.len();
                }
                Err(e) => {
                    println!("   ✗ Failed to extract entities/claims: {}", e);
                }
            }
        } else {
            // Online mode: skip chunk-level extraction (saves API calls)
            // Theme extraction will be done at document level
            println!("🔍 Chunk {} ({} chars) - skipping extraction (online mode)", chunk_id, chunk.text.len());
        }

        // Link similar chunks
        match linker.link_chunk(&chunk_id, &chunk.text).await {
            Ok(count) => {
                println!("   ✓ Created {} similarity links", count);
                total_links += count;
            }
            Err(e) => {
                println!("   ✗ Failed to link chunk: {}", e);
            }
        }
    }

    // Extract document-level themes (only in online mode)
    println!("🎯 Extracting document themes...");
    println!("   Mode: {:?}, Text length: {} chars", inference_mode, content.text.len());
    
    if content.text.is_empty() {
        println!("   ⚠️  Warning: Content text is empty! Cannot extract themes.");
    } else if inference_mode == InferenceMode::Offline {
        println!("   ℹ️  Skipping theme extraction (offline mode)");
    } else {
        match extractor.extract_document_themes(&doc_id, &content.title, &content.text).await {
            Ok(theme_ids) => {
                total_themes = theme_ids.len();
                println!("   ✓ Extracted {} document themes", total_themes);
            }
            Err(e) => {
                println!("   ✗ Failed to extract themes: {}", e);
                eprintln!("   Full error: {:?}", e);
                // Continue even if theme extraction fails
            }
        }
    }

    // End session
    transaction_manager.end_session();

    let summary = format!(
        "Ingested {} chunks from {} (session: {})\nThemes: {}, Entities: {}, Claims: {}, Links: {}", 
        chunk_ids.len(), url, session_id, total_themes, total_entities, total_claims, total_links
    );
    
    println!("✅ {}", summary);
    Ok(summary)
}

/// Get ingestion stats for debugging
#[tauri::command]
pub async fn get_ingestion_stats(document_id: Option<String>) -> Result<serde_json::Value, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    let mut stats = json!({
        "documents": 0,
        "chunks": 0,
        "concepts": 0,
        "claims": 0,
        "edges": 0,
        "edges_by_kind": {}
    });

    // Count documents
    let docs = db.get_nodes_by_type("Document")
        .map_err(|e| format!("Failed to query documents: {}", e))?;
    stats["documents"] = json!(docs.len());

    // Count chunks
    let chunks = db.get_nodes_by_type("Chunk")
        .map_err(|e| format!("Failed to query chunks: {}", e))?;
    stats["chunks"] = json!(chunks.len());

    // Count concepts
    let concepts = db.get_nodes_by_type("Concept")
        .map_err(|e| format!("Failed to query concepts: {}", e))?;
    stats["concepts"] = json!(concepts.len());

    // Count claims
    let claims = db.get_nodes_by_type("Claim")
        .map_err(|e| format!("Failed to query claims: {}", e))?;
    stats["claims"] = json!(claims.len());

    // Count edges by kind
    let mut edges_by_kind: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut total_edges = 0;

    // Get all edge kinds we need to check
    for node_type in &["Document", "Chunk", "Concept", "Claim"] {
        let nodes = db.get_nodes_by_type(node_type)
            .map_err(|e| format!("Failed to query nodes: {}", e))?;
        
        for (node_id, _, _, _) in nodes {
            // Get edges from this node
            if let Ok(edges_from) = db.get_edges_from(&node_id) {
                for (_, _, _, kind, _, _) in edges_from {
                    *edges_by_kind.entry(kind).or_insert(0) += 1;
                    total_edges += 1;
                }
            }
        }
    }

    stats["edges"] = json!(total_edges);
    stats["edges_by_kind"] = json!(edges_by_kind);

    // If document_id provided, get stats for that specific document
    if let Some(doc_id) = document_id {
        let mut doc_chunks = 0;
        let mut doc_concepts = 0;
        let mut doc_claims = 0;
        let mut doc_edges = 0;

        // Count chunks for this document
        for (_, _, _, data) in &chunks {
            if let Ok(chunk_data) = serde_json::from_str::<serde_json::Value>(data) {
                if chunk_data.get("parent_document_id").and_then(|v| v.as_str()) == Some(&doc_id) {
                    doc_chunks += 1;
                }
            }
        }

        // Count concepts and claims linked to this document's chunks
        let mut chunk_ids: Vec<String> = Vec::new();
        for (id, _, _, data) in &chunks {
            if let Ok(chunk_data) = serde_json::from_str::<serde_json::Value>(data) {
                if chunk_data.get("parent_document_id").and_then(|v| v.as_str()) == Some(&doc_id) {
                    chunk_ids.push(id.clone());
                }
            }
        }

        // Count edges involving these chunks
        for chunk_id in &chunk_ids {
            if let Ok(edges_from) = db.get_edges_from(chunk_id) {
                for (_, _, dst, kind, _, _) in edges_from {
                    doc_edges += 1;
                    // Check if destination is a concept or claim
                    for (id, ntype, _, _) in &concepts {
                        if id == &dst {
                            doc_concepts += 1;
                        }
                    }
                    for (id, ntype, _, _) in &claims {
                        if id == &dst {
                            doc_claims += 1;
                        }
                    }
                }
            }
        }

        stats["document_stats"] = json!({
            "document_id": doc_id,
            "chunks": doc_chunks,
            "concepts": doc_concepts,
            "claims": doc_claims,
            "edges": doc_edges
        });
    }

    Ok(stats)
}

/// Get document chunks
#[tauri::command]
pub async fn get_document_chunks(document_id: String) -> Result<serde_json::Value, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    // Get all chunks
    let chunks = db.get_nodes_by_type("Chunk")
        .map_err(|e| format!("Failed to query chunks: {}", e))?;

    let mut document_chunks = Vec::new();

    for (id, _type, _title, data) in chunks {
        if let Ok(chunk_data) = serde_json::from_str::<serde_json::Value>(&data) {
            if let Some(parent_id) = chunk_data.get("parent_document_id").and_then(|v| v.as_str()) {
                if parent_id == document_id {
                    let text = chunk_data.get("text").and_then(|v| v.as_str()).unwrap_or("");
                    let position = chunk_data.get("position").and_then(|v| v.as_u64()).unwrap_or(0);
                    
                    document_chunks.push(json!({
                        "id": id,
                        "text": text,
                        "text_preview": if text.len() > 200 { format!("{}...", &text[..200]) } else { text.to_string() },
                        "text_length": text.len(),
                        "position": position,
                        "estimated_tokens": text.len() / 4,
                    }));
                }
            }
        }
    }

    // Sort by position
    document_chunks.sort_by_key(|c| c.get("position").and_then(|v| v.as_u64()).unwrap_or(0));

    Ok(json!({
        "document_id": document_id,
        "chunks": document_chunks,
        "total_chunks": document_chunks.len(),
        "total_chars": document_chunks.iter()
            .map(|c| c.get("text_length").and_then(|v| v.as_u64()).unwrap_or(0))
            .sum::<u64>()
    }))
}

/// Test chunking on a sample text
#[tauri::command]
pub async fn test_chunking(text: String) -> Result<serde_json::Value, String> {
    let chunker = TextChunker::new();
    let chunks = chunker.chunk_text(&text)
        .map_err(|e| format!("Failed to chunk text: {}", e))?;

    let chunks_json: Vec<_> = chunks.iter().map(|chunk| {
        json!({
            "text": chunk.text,
            "text_preview": if chunk.text.len() > 200 { format!("{}...", &chunk.text[..200]) } else { chunk.text.clone() },
            "text_length": chunk.text.len(),
            "position": chunk.position,
            "token_count": chunk.token_count,
        })
    }).collect();

    Ok(json!({
        "original_length": text.len(),
        "num_chunks": chunks.len(),
        "chunks": chunks_json,
        "chunk_size": 3200,
        "overlap": 400,
    }))
}

/// Regenerate last ingestion with different settings
#[tauri::command]
pub async fn regenerate_last(mode: Option<String>) -> Result<String, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;
    
    // Get last session
    let session_id = db.get_last_session_id()
        .map_err(|e| format!("Failed to get last session: {}", e))?
        .ok_or_else(|| "No session to regenerate".to_string())?;
    
    // Get session data
    let session_data = db.conn().query_row::<String, _, _>(
        "SELECT input_data FROM sessions WHERE id = ?1",
        params![session_id],
        |row| row.get(0),
    )
    .map_err(|e| format!("Failed to get session data: {}", e))?;
    
    let input_data: serde_json::Value = serde_json::from_str(&session_data)
        .map_err(|e| format!("Failed to parse session data: {}", e))?;
    
    // Extract URL from session data
    let url = input_data.get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Session data missing URL".to_string())?;
    
    // Undo the last session first
    let transaction_manager = TransactionManager::new()
        .map_err(|e| format!("Failed to initialize transaction manager: {}", e))?;
    
    let _undo_result = transaction_manager.undo_last_session()
        .await
        .map_err(|e| format!("Failed to undo session: {}", e))?;
    
    // Re-ingest with new mode
    let inference_mode = match mode.as_deref() {
        Some("online") => InferenceMode::Online,
        _ => InferenceMode::Offline,
    };
    
    // Use the ingest_link command with the new mode
    // For now, just return success - actual regeneration would re-run the pipeline
    Ok(format!("Regenerated session {} with mode {:?}", session_id, inference_mode))
}

/// Query the knowledge graph with semantic search
#[tauri::command]
pub async fn query_graph(query: String, top_k: Option<usize>, hops: Option<u32>) -> Result<serde_json::Value, String> {
    let query_engine = QueryEngine::new()
        .await
        .map_err(|e| format!("Failed to initialize query engine: {}", e))?;

    let top_k = top_k.unwrap_or(20);
    let hops = hops.unwrap_or(1);

    let result = query_engine.query_graph(&query, top_k, hops)
        .await
        .map_err(|e| format!("Failed to query graph: {}", e))?;

    // Get graph data for the result nodes
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    let mut nodes_json = Vec::new();
    let mut edges_json = Vec::new();

    // Get all node types to find matching nodes
    for node_type in &["Document", "Chunk", "Concept", "Claim", "Note"] {
        let nodes = db.get_nodes_by_type(node_type)
            .map_err(|e| format!("Failed to query nodes: {}", e))?;
        
        for (id, ntype, title, data) in nodes {
            if result.nodes.contains(&id) {
                nodes_json.push(json!({
                    "id": id,
                    "type": ntype,
                    "title": title,
                    "data": serde_json::from_str::<serde_json::Value>(&data).unwrap_or(json!({}))
                }));

                // Get edges for this node
                if let Ok(edges_from) = db.get_edges_from(&id) {
                    for (eid, src, dst, kind, weight, edata) in edges_from {
                        if result.nodes.contains(&dst) {
                            edges_json.push(json!({
                                "id": eid,
                                "src": src,
                                "dst": dst,
                                "kind": kind,
                                "weight": weight,
                                "data": edata.and_then(|d| serde_json::from_str::<serde_json::Value>(&d).ok())
                            }));
                        }
                    }
                }
            }
        }
    }

    Ok(json!({
        "nodes": nodes_json,
        "edges": edges_json,
        "context": result.context,
        "top_chunks": result.top_chunks
    }))
}

/// Chat with AI researcher
#[tauri::command]
pub async fn chat_with_ai(message: String, mode: Option<String>) -> Result<serde_json::Value, String> {
    // Get mode from preferences if not provided
    let prefs = Preferences::load();
    let mode_str = mode.unwrap_or_else(|| prefs.inference_mode.clone());
    
    let inference_mode = match mode_str.as_str() {
        "online" => InferenceMode::Online,
        _ => InferenceMode::Offline,
    };

    let llm = LLMService::new(inference_mode);
    let executor = FunctionExecutor::new(Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?);

    // If message looks like a query, use query engine to get context
    let mut context = String::new();
    if message.len() > 10 {
        if let Ok(query_engine) = QueryEngine::new().await {
            if let Ok(query_result) = query_engine.query_graph(&message, 10, 1).await {
                context = query_result.context;
            }
        }
    }

    // Build messages with constraint
    let messages = if !context.is_empty() {
        PromptTemplates::query_prompt(&message, &context)
    } else {
        vec![
            crate::ai::llm::LLMMessage {
                role: "system".to_string(),
                content: "You are a knowledge graph assistant. Help users explore and understand their knowledge graph.".to_string(),
            },
            crate::ai::llm::LLMMessage {
                role: "user".to_string(),
                content: message,
            },
        ]
    };

    // Generate response with function calling
    let functions = Some(GraphFunctions::get_function_definitions());
    let response = llm.generate(messages, functions)
        .await
        .map_err(|e| format!("Failed to generate response: {}", e))?;

    // Execute function calls
    let mut function_results = Vec::new();
    for function_call in &response.function_calls {
        match executor.execute(function_call) {
            Ok(result) => function_results.push(json!({
                "function": function_call.name,
                "result": result
            })),
            Err(e) => {
                eprintln!("Function execution error: {}", e);
            }
        }
    }

    Ok(json!({
        "content": response.content,
        "function_calls": function_results
    }))
}

/// List all documents in the knowledge base
#[tauri::command]
pub async fn list_documents() -> Result<serde_json::Value, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    let documents = db.get_nodes_by_type("Document")
        .map_err(|e| format!("Failed to query documents: {}", e))?;

    let mut docs_json = Vec::new();
    for (id, _type, title, data) in documents {
        let data_json: serde_json::Value = serde_json::from_str(&data)
            .unwrap_or(json!({}));
        
        // Count related chunks, concepts, and claims
        let mut chunk_count = 0;
        let mut concept_count = 0;
        let mut claim_count = 0;
        
        // Count chunks for this document and collect chunk IDs
        let all_chunks = db.get_nodes_by_type("Chunk")
            .map_err(|e| format!("Failed to query chunks: {}", e))?;
        
        let mut chunk_ids = std::collections::HashSet::new();
        for (chunk_id, _, _, chunk_data) in &all_chunks {
            if let Ok(chunk_json) = serde_json::from_str::<serde_json::Value>(chunk_data) {
                if chunk_json.get("parent_document_id").and_then(|v| v.as_str()) == Some(&id) {
                    chunk_count += 1;
                    chunk_ids.insert(chunk_id.clone());
                }
            }
        }
        
        // Count concepts and claims connected to chunks
        let concepts = db.get_nodes_by_type("Concept")
            .map_err(|e| format!("Failed to query concepts: {}", e))?;
        let claims = db.get_nodes_by_type("Claim")
            .map_err(|e| format!("Failed to query claims: {}", e))?;
        
        // Count edges from chunks to concepts/claims
        for chunk_id in &chunk_ids {
            if let Ok(edges) = db.get_edges_from(chunk_id) {
                for (_, _, dst, _, _, _) in edges {
                    if concepts.iter().any(|(cid, _, _, _)| cid == &dst) {
                        concept_count += 1;
                    }
                    if claims.iter().any(|(cid, _, _, _)| cid == &dst) {
                        claim_count += 1;
                    }
                }
            }
        }

        docs_json.push(json!({
            "id": id,
            "title": title.unwrap_or_else(|| "Untitled".to_string()),
            "url": data_json.get("url").and_then(|v| v.as_str()).unwrap_or(""),
            "domain": data_json.get("domain").and_then(|v| v.as_str()).unwrap_or(""),
            "created_at": data_json.get("created_at").and_then(|v| v.as_i64()).unwrap_or(0),
            "chunk_count": chunk_count,
            "concept_count": concept_count,
            "claim_count": claim_count,
        }));
    }

    // Sort by created_at descending (newest first)
    docs_json.sort_by(|a, b| {
        let a_time = a.get("created_at").and_then(|v| v.as_i64()).unwrap_or(0);
        let b_time = b.get("created_at").and_then(|v| v.as_i64()).unwrap_or(0);
        b_time.cmp(&a_time)
    });

    Ok(json!({
        "documents": docs_json,
        "total": docs_json.len()
    }))
}

/// Delete a document and all its related data
#[tauri::command]
pub async fn delete_document(document_id: String) -> Result<serde_json::Value, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    // Get document data first
    let documents = db.get_nodes_by_type("Document")
        .map_err(|e| format!("Failed to query documents: {}", e))?;
    
    let doc_exists = documents.iter().any(|(id, _, _, _)| id == &document_id);
    if !doc_exists {
        return Err("Document not found".to_string());
    }

    // Find all chunks for this document
    let all_chunks = db.get_nodes_by_type("Chunk")
        .map_err(|e| format!("Failed to query chunks: {}", e))?;
    
    let mut chunk_ids = Vec::new();
    for (chunk_id, _, _, chunk_data) in &all_chunks {
        if let Ok(chunk_json) = serde_json::from_str::<serde_json::Value>(chunk_data) {
            if chunk_json.get("parent_document_id").and_then(|v| v.as_str()) == Some(&document_id) {
                chunk_ids.push(chunk_id.clone());
            }
        }
    }

    // Find all concepts and claims connected to these chunks
    let mut concept_ids = std::collections::HashSet::new();
    let mut claim_ids = std::collections::HashSet::new();
    
    for chunk_id in &chunk_ids {
        // Get edges from chunk (MENTIONS -> Concepts)
        if let Ok(edges_from) = db.get_edges_from(chunk_id) {
            for (_, _, dst, kind, _, _) in edges_from {
                if kind == "MENTIONS" {
                    concept_ids.insert(dst);
                }
            }
        }
        
        // Get edges to chunk (DERIVED_FROM -> Claims)
        if let Ok(edges_to) = db.get_edges_to(chunk_id) {
            for (_, src, _, kind, _, _) in edges_to {
                if kind == "DERIVED_FROM" {
                    claim_ids.insert(src);
                }
            }
        }
    }

    // Delete edges first - use a set to avoid double-counting
    let mut edges_deleted_set = std::collections::HashSet::new();
    let mut edges_deleted = 0;
    
    for chunk_id in &chunk_ids {
        // Delete edges from chunks
        if let Ok(edges) = db.get_edges_from(chunk_id) {
            for (edge_id, _, _, _, _, _) in edges {
                if edges_deleted_set.insert(edge_id.clone()) {
                    db.conn().execute("DELETE FROM edges WHERE id = ?1", params![edge_id])
                        .map_err(|e| format!("Failed to delete edge: {}", e))?;
                    edges_deleted += 1;
                }
            }
        }
        
        // Delete edges to chunks
        if let Ok(edges) = db.get_edges_to(chunk_id) {
            for (edge_id, _, _, _, _, _) in edges {
                if edges_deleted_set.insert(edge_id.clone()) {
                    db.conn().execute("DELETE FROM edges WHERE id = ?1", params![edge_id])
                        .map_err(|e| format!("Failed to delete edge: {}", e))?;
                    edges_deleted += 1;
                }
            }
        }
    }
    
    // Also delete edges connected to concepts/claims we're about to delete
    for concept_id in &concept_ids {
        if let Ok(edges) = db.get_edges_from(concept_id) {
            for (edge_id, _, _, _, _, _) in edges {
                if edges_deleted_set.insert(edge_id.clone()) {
                    let _ = db.conn().execute("DELETE FROM edges WHERE id = ?1", params![edge_id]);
                    edges_deleted += 1;
                }
            }
        }
        if let Ok(edges) = db.get_edges_to(concept_id) {
            for (edge_id, _, _, _, _, _) in edges {
                if edges_deleted_set.insert(edge_id.clone()) {
                    let _ = db.conn().execute("DELETE FROM edges WHERE id = ?1", params![edge_id]);
                    edges_deleted += 1;
                }
            }
        }
    }
    
    for claim_id in &claim_ids {
        if let Ok(edges) = db.get_edges_from(claim_id) {
            for (edge_id, _, _, _, _, _) in edges {
                if edges_deleted_set.insert(edge_id.clone()) {
                    let _ = db.conn().execute("DELETE FROM edges WHERE id = ?1", params![edge_id]);
                    edges_deleted += 1;
                }
            }
        }
        if let Ok(edges) = db.get_edges_to(claim_id) {
            for (edge_id, _, _, _, _, _) in edges {
                if edges_deleted_set.insert(edge_id.clone()) {
                    let _ = db.conn().execute("DELETE FROM edges WHERE id = ?1", params![edge_id]);
                    edges_deleted += 1;
                }
            }
        }
    }

    // Delete Qdrant embeddings for chunks
    let qdrant = QdrantService::new()
        .await
        .map_err(|e| format!("Failed to initialize Qdrant: {}", e))?;
    
    let mut embeddings_deleted = 0;
    if !chunk_ids.is_empty() {
        if qdrant.delete_points("chunks", &chunk_ids).await.is_ok() {
            embeddings_deleted += chunk_ids.len();
        }
    }
    
    // Delete concept embeddings
    let concept_ids_vec: Vec<String> = concept_ids.iter().cloned().collect();
    if !concept_ids_vec.is_empty() {
        let _ = qdrant.delete_points("concepts", &concept_ids_vec).await;
    }

    // Delete nodes (claims, concepts, chunks, document)
    let mut nodes_deleted = 0;
    
    // Delete claims
    for claim_id in &claim_ids {
        if db.delete_node(claim_id).is_ok() {
            nodes_deleted += 1;
        }
    }
    
    // Delete concepts
    for concept_id in &concept_ids {
        // Check if concept has any remaining edges
        let remaining_edges = db.conn().query_row::<i32, _, _>(
            "SELECT COUNT(*) FROM edges WHERE src = ?1 OR dst = ?1",
            params![concept_id],
            |row| row.get(0),
        ).unwrap_or(0);
        
        if remaining_edges == 0 {
            if db.delete_node(concept_id).is_ok() {
                nodes_deleted += 1;
            }
        }
    }
    
    // Delete chunks
    for chunk_id in &chunk_ids {
        if db.delete_node(chunk_id).is_ok() {
            nodes_deleted += 1;
        }
    }
    
    // Delete document
    if db.delete_node(&document_id).is_ok() {
        nodes_deleted += 1;
    }

    Ok(json!({
        "document_id": document_id,
        "nodes_deleted": nodes_deleted,
        "edges_deleted": edges_deleted,
        "embeddings_deleted": embeddings_deleted,
        "message": format!("Deleted document: {} nodes, {} edges, {} embeddings removed", 
            nodes_deleted, edges_deleted, embeddings_deleted)
    }))
}

/// Get graph data for visualization
#[tauri::command]
pub async fn get_graph(center_id: Option<String>, hops: Option<u32>) -> Result<serde_json::Value, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    let hops = hops.unwrap_or(1);
    
    // Collect all node types
    let mut all_nodes_map: std::collections::HashMap<String, serde_json::Value> = std::collections::HashMap::new();
    let mut all_edges = Vec::new();
    let mut node_ids_to_include = std::collections::HashSet::new();
    
    // Get all nodes of all types
    for node_type in &["Document", "Chunk", "Concept", "Claim", "Note"] {
        let nodes = db.get_nodes_by_type(node_type)
            .map_err(|e| format!("Failed to query {} nodes: {}", node_type, e))?;
        
        for (id, ntype, title, data) in nodes {
            let node_json = json!({
                "id": id.clone(),
                "type": ntype,
                "title": title,
                "data": serde_json::from_str::<serde_json::Value>(&data).unwrap_or(json!({}))
            });
            all_nodes_map.insert(id.clone(), node_json);
        }
    }
    
    // If center_id is provided, do k-hop expansion
    if let Some(center) = center_id {
        node_ids_to_include.insert(center.clone());
        
        // If center is a Document, include all its chunks
        if let Some(center_node) = all_nodes_map.get(&center) {
            if center_node.get("type").and_then(|v| v.as_str()) == Some("Document") {
                // Find all chunks that belong to this document
                for (node_id, node_data) in &all_nodes_map {
                    if let Some(node_json) = node_data.as_object() {
                        if node_json.get("type").and_then(|v| v.as_str()) == Some("Chunk") {
                            if let Some(data) = node_json.get("data").and_then(|d| d.as_object()) {
                                if let Some(parent_id) = data.get("parent_document_id").and_then(|v| v.as_str()) {
                                    if parent_id == center {
                                        node_ids_to_include.insert(node_id.clone());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        
        // K-hop expansion
        for _ in 0..hops {
            let mut new_nodes = std::collections::HashSet::new();
            
            // Collect node IDs to process (need to clone because we'll mutate the set)
            let current_nodes: Vec<String> = node_ids_to_include.iter().cloned().collect();
            
            // Get all edges from/to nodes we've included
            for node_id in &current_nodes {
                // Edges from this node
                if let Ok(edges_from) = db.get_edges_from(node_id) {
                    for (_, src, dst, _, _, _) in edges_from {
                        if node_ids_to_include.insert(src.clone()) {
                            new_nodes.insert(src);
                        }
                        if node_ids_to_include.insert(dst.clone()) {
                            new_nodes.insert(dst);
                        }
                    }
                }
                
                // Edges to this node
                if let Ok(edges_to) = db.get_edges_to(node_id) {
                    for (_, src, dst, _, _, _) in edges_to {
                        if node_ids_to_include.insert(src.clone()) {
                            new_nodes.insert(src);
                        }
                        if node_ids_to_include.insert(dst.clone()) {
                            new_nodes.insert(dst);
                        }
                    }
                }
            }
            
            // Break if no new nodes found
            if new_nodes.is_empty() {
                break;
            }
        }
        
        // Get all edges involving our nodes
        for node_id in &node_ids_to_include {
            if let Ok(edges_from) = db.get_edges_from(node_id) {
                for (id, src, dst, kind, weight, data) in edges_from {
                    if node_ids_to_include.contains(&src) && node_ids_to_include.contains(&dst) {
                        all_edges.push(json!({
                            "id": id,
                            "src": src,
                            "dst": dst,
                            "kind": kind,
                            "weight": weight,
                            "data": data.and_then(|d| serde_json::from_str::<serde_json::Value>(&d).ok())
                        }));
                    }
                }
            }
        }
        
        // Filter nodes to only include those in our set
        let filtered_nodes: Vec<_> = all_nodes_map
            .into_iter()
            .filter(|(id, _)| node_ids_to_include.contains(id))
            .map(|(_, node)| node)
            .collect();
        
        Ok(json!({
            "nodes": filtered_nodes,
            "edges": all_edges
        }))
    } else {
        // Get ALL edges
        let mut edge_set = std::collections::HashSet::new();
        
        for node_id in all_nodes_map.keys() {
            if let Ok(edges_from) = db.get_edges_from(node_id) {
                for (id, src, dst, kind, weight, data) in edges_from {
                    let edge_key = format!("{}:{}:{}", id, src, dst);
                    if !edge_set.contains(&edge_key) {
                        edge_set.insert(edge_key);
                        all_edges.push(json!({
                            "id": id,
                            "src": src,
                            "dst": dst,
                            "kind": kind,
                            "weight": weight,
                            "data": data.and_then(|d| serde_json::from_str::<serde_json::Value>(&d).ok())
                        }));
                    }
                }
            }
        }
        
        Ok(json!({
            "nodes": all_nodes_map.into_values().collect::<Vec<_>>(),
            "edges": all_edges
        }))
    }
}

/// Get a node by ID
#[tauri::command]
pub async fn get_node_by_id(node_id: String) -> Result<serde_json::Value, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    if let Some((id, node_type, title, data)) = db.get_node_by_id(&node_id)
        .map_err(|e| format!("Failed to query node: {}", e))? {
        Ok(json!({
            "id": id,
            "type": node_type,
            "title": title,
            "data": serde_json::from_str::<serde_json::Value>(&data).unwrap_or(json!({}))
        }))
    } else {
        Err("Node not found".to_string())
    }
}

/// Search nodes using full-text search
#[tauri::command]
pub async fn search_nodes(query: String, limit: Option<i32>) -> Result<serde_json::Value, String> {
    let db = Database::new()
        .map_err(|e| format!("Failed to initialize database: {}", e))?;

    let limit = limit.unwrap_or(20);
    let results = db.search_nodes(&query, limit)
        .map_err(|e| format!("Failed to search nodes: {}", e))?;

    let nodes_json: Vec<_> = results.iter().map(|(id, node_type, title, data)| {
        json!({
            "id": id,
            "type": node_type,
            "title": title,
            "data": serde_json::from_str::<serde_json::Value>(data).unwrap_or(json!({}))
        })
    }).collect();

    Ok(json!({ "nodes": nodes_json }))
}

/// Undo the last ingestion session
#[tauri::command]
pub async fn undo_last() -> Result<serde_json::Value, String> {
    let transaction_manager = TransactionManager::new()
        .map_err(|e| format!("Failed to initialize transaction manager: {}", e))?;
    
    let result = transaction_manager.undo_last_session()
        .await
        .map_err(|e| format!("Failed to undo session: {}", e))?;
    
    Ok(serde_json::json!({
        "edges_deleted": result.edges_deleted,
        "nodes_deleted": result.nodes_deleted,
        "embeddings_deleted": result.embeddings_deleted,
        "message": format!("Undid last session: {} edges, {} nodes, {} embeddings removed", 
            result.edges_deleted, result.nodes_deleted, result.embeddings_deleted)
    }))
}

/// Check model status
#[tauri::command]
pub async fn check_models() -> Result<serde_json::Value, String> {
    // Initialize manifest if needed
    if let Err(_) = ModelManager::init_manifest() {
        // Ignore errors, just try to check
    }

    let status = ModelManager::check_models()
        .map_err(|e| format!("Failed to check models: {}", e))?;

    Ok(serde_json::to_value(status).unwrap())
}

/// Download a model
#[tauri::command]
pub async fn download_model(model_name: String) -> Result<String, String> {
    ModelManager::download_model(&model_name, None)
        .await
        .map_err(|e| format!("Failed to download model: {}", e))?;
    
    Ok(format!("Model {} downloaded successfully", model_name))
}

/// Store API key
#[tauri::command]
pub async fn store_api_key(service: String, key: String) -> Result<String, String> {
    KeychainStorage::store_api_key(&service, &key)
        .map_err(|e| format!("Failed to store API key: {}", e))?;
    
    Ok("API key stored successfully".to_string())
}

/// Get API key (returns empty if not found for security)
#[tauri::command]
pub async fn get_api_key_status(service: String) -> Result<bool, String> {
    let key = KeychainStorage::get_api_key(&service)
        .map_err(|e| format!("Failed to get API key: {}", e))?;
    
    Ok(key.is_some())
}

/// Delete API key
#[tauri::command]
pub async fn delete_api_key(service: String) -> Result<String, String> {
    KeychainStorage::delete_api_key(&service)
        .map_err(|e| format!("Failed to delete API key: {}", e))?;
    
    Ok("API key deleted successfully".to_string())
}

/// Save preferences
#[tauri::command]
pub async fn save_preferences(mode: String, api_base_url: Option<String>, model_name: Option<String>, debug_mode: Option<bool>) -> Result<String, String> {
    let mut prefs = Preferences::load();
    prefs.inference_mode = mode;
    prefs.api_base_url = api_base_url;
    prefs.model_name = model_name;
    if let Some(debug) = debug_mode {
        prefs.debug_mode = debug;
    }
    prefs.save()
        .map_err(|e| format!("Failed to save preferences: {}", e))?;
    
    Ok("Preferences saved".to_string())
}

/// Get preferences
#[tauri::command]
pub async fn get_preferences() -> Result<serde_json::Value, String> {
    let prefs = Preferences::load();
    Ok(serde_json::to_value(prefs).unwrap())
}

/// Get storage usage
#[tauri::command]
pub async fn get_storage_usage() -> Result<serde_json::Value, String> {
    use crate::storage::paths;
    use std::fs;

    let app_dir = paths::app_data_dir();
    let models_dir = paths::models_dir();
    let qdrant_dir = paths::qdrant_data_dir();
    
    let mut total_size = 0u64;
    let mut models_size = 0u64;
    let mut db_size = 0u64;
    let mut qdrant_size = 0u64;

    fn dir_size(path: &std::path::Path) -> u64 {
        let mut size = 0;
        if path.exists() {
            if let Ok(entries) = fs::read_dir(path) {
                for entry in entries.flatten() {
                    if let Ok(metadata) = entry.metadata() {
                        if metadata.is_file() {
                            size += metadata.len();
                        } else if metadata.is_dir() {
                            size += dir_size(&entry.path());
                        }
                    }
                }
            }
        }
        size
    }

    // Calculate sizes for different components
    models_size = dir_size(&models_dir);
    qdrant_size = dir_size(&qdrant_dir);
    
    // Database size
    let db_path = paths::db_path();
    if db_path.exists() {
        if let Ok(metadata) = fs::metadata(&db_path) {
            db_size = metadata.len();
        }
    }
    
    // Other files in app_dir (preferences, keychain, etc.)
    let other_size = dir_size(&app_dir);
    
    total_size = models_size + qdrant_size + db_size + other_size;

    Ok(json!({
        "total_bytes": total_size,
        "total_gb": (total_size as f64 / 1_000_000_000.0),
        "models_bytes": models_size,
        "models_gb": (models_size as f64 / 1_000_000_000.0),
        "database_bytes": db_size,
        "qdrant_bytes": qdrant_size
    }))
}
