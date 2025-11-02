// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

mod storage;
mod models;
mod ingestion;
mod ai;
mod graph;
mod commands;

use models::manager::ModelManager;

use commands::*;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            ingest_link,
            get_graph,
            search_nodes,
            get_node_by_id,
            undo_last,
            regenerate_last,
            query_graph,
            chat_with_ai,
            check_models,
            download_model,
            store_api_key,
            get_api_key_status,
            delete_api_key,
            get_storage_usage,
            save_preferences,
            get_preferences,
            get_document_chunks,
            test_chunking,
            get_ingestion_stats,
            list_documents,
            delete_document
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
