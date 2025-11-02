import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useStore } from '../store/useStore';
import { Trash2, ExternalLink, Calendar, FileText, Hash, MessageSquare, AlertTriangle } from 'lucide-react';

interface Document {
  id: string;
  title: string;
  url: string;
  domain: string;
  created_at: number;
  chunk_count: number;
  concept_count: number;
  claim_count: number;
}

export function KnowledgeBase() {
  const { setSelectedNodeId, setGraphData } = useStore();
  const [documents, setDocuments] = useState<Document[]>([]);
  const [loading, setLoading] = useState(true);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<{ id: string; title: string } | null>(null);

  useEffect(() => {
    loadDocuments();
  }, []);

  const loadDocuments = async () => {
    setLoading(true);
    try {
      const data = await invoke('list_documents') as { documents: Document[]; total: number };
      setDocuments(data.documents);
    } catch (error) {
      console.error('Failed to load documents:', error);
    } finally {
      setLoading(false);
    }
  };

  const handleDeleteClick = (e: React.MouseEvent, documentId: string, title: string) => {
    e.preventDefault();
    e.stopPropagation();
    console.log('Delete button clicked, showing confirmation');
    setConfirmDelete({ id: documentId, title });
  };

  const handleConfirmDelete = async () => {
    if (!confirmDelete) return;
    
    const { id: documentId } = confirmDelete;
    console.log('User confirmed deletion, proceeding...');
    setDeleting(documentId);
    setConfirmDelete(null);
    
    try {
      console.log('Calling delete_document with:', documentId);
      // Tauri converts camelCase to snake_case, so documentId -> document_id
      const result = await invoke('delete_document', { documentId }) as {
        nodes_deleted: number;
        edges_deleted: number;
        embeddings_deleted: number;
        message: string;
      };
      
      console.log('Delete result:', result);
      
      // Reload documents list
      await loadDocuments();
      
      // Reload graph to reflect changes
      const graphData = await invoke('get_graph', { centerId: null, hops: 1 }) as { nodes: any[]; edges: any[] };
      setGraphData({
        nodes: graphData.nodes,
        links: graphData.edges.map((edge: any) => ({
          source: edge.src,
          target: edge.dst,
          ...edge,
        })),
      });
      
      // Show success message
      console.log('Successfully deleted:', result.message);
    } catch (error) {
      console.error('Failed to delete document:', error);
      const errorMessage = error instanceof Error ? error.message : String(error);
      alert(`Failed to delete document: ${errorMessage}`);
    } finally {
      setDeleting(null);
    }
  };

  const handleCancelDelete = () => {
    console.log('Delete cancelled');
    setConfirmDelete(null);
  };

  const handleSelectDocument = (documentId: string) => {
    setSelectedNodeId(documentId);
  };

  const formatDate = (timestamp: number) => {
    if (timestamp === 0) return 'Unknown';
    return new Date(timestamp * 1000).toLocaleDateString('en-US', {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  };

  if (loading) {
    return (
      <div className="h-full flex items-center justify-center">
        <div className="text-gray-400">Loading documents...</div>
      </div>
    );
  }

  if (documents.length === 0) {
    return (
      <div className="h-full flex items-center justify-center">
        <div className="text-center">
          <FileText className="w-12 h-12 text-gray-600 mx-auto mb-4" />
          <p className="text-gray-400 mb-2">No documents yet</p>
          <p className="text-sm text-gray-500">Paste a URL in the input above to start building your knowledge base</p>
        </div>
      </div>
    );
  }

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Header */}
      <div className="p-4 border-b border-gray-700">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-semibold">Knowledge Base</h2>
          <span className="text-sm text-gray-400">{documents.length} document{documents.length !== 1 ? 's' : ''}</span>
        </div>
      </div>

      {/* Documents List */}
      <div className="flex-1 overflow-y-auto p-4 space-y-3">
        {documents.map((doc) => (
          <div
            key={doc.id}
            className="bg-gray-700 rounded-lg p-4 hover:bg-gray-650 transition-colors border border-gray-600"
          >
            <div className="flex items-start justify-between gap-4">
              <div className="flex-1 min-w-0">
                <div className="flex items-start gap-2 mb-2">
                  <FileText className="w-5 h-5 text-blue-400 flex-shrink-0 mt-0.5" />
                  <div className="flex-1 min-w-0">
                    <h3
                      className="font-medium text-white mb-1 cursor-pointer hover:text-blue-400 transition-colors line-clamp-2"
                      onClick={() => {
                        console.log('Title clicked:', doc.id);
                        handleSelectDocument(doc.id);
                      }}
                      title={doc.title}
                    >
                      {doc.title || 'Untitled Document'}
                    </h3>
                    <a
                      href={doc.url}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="text-sm text-blue-400 hover:text-blue-300 flex items-center gap-1 mb-2"
                      onClick={(e) => e.stopPropagation()}
                    >
                      <ExternalLink className="w-3 h-3" />
                      <span className="truncate">{doc.url}</span>
                    </a>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-4 text-xs text-gray-400">
                  {doc.domain && (
                    <div className="flex items-center gap-1">
                      <span className="font-medium">{doc.domain}</span>
                    </div>
                  )}
                  <div className="flex items-center gap-1">
                    <Calendar className="w-3 h-3" />
                    <span>{formatDate(doc.created_at)}</span>
                  </div>
                </div>

                <div className="flex items-center gap-4 mt-3 text-xs">
                  <div className="flex items-center gap-1 text-gray-400">
                    <FileText className="w-3 h-3" />
                    <span>{doc.chunk_count} chunks</span>
                  </div>
                  <div className="flex items-center gap-1 text-amber-400">
                    <Hash className="w-3 h-3" />
                    <span>{doc.concept_count} concepts</span>
                  </div>
                  <div className="flex items-center gap-1 text-red-400">
                    <MessageSquare className="w-3 h-3" />
                    <span>{doc.claim_count} claims</span>
                  </div>
                </div>
              </div>

              <div className="flex-shrink-0">
                <button
                  onClick={(e) => handleDeleteClick(e, doc.id, doc.title)}
                  disabled={deleting === doc.id}
                  className="p-2 text-red-400 hover:text-red-300 hover:bg-red-900/20 rounded transition-colors disabled:opacity-50 disabled:cursor-not-allowed"
                  title="Delete document"
                  type="button"
                >
                  {deleting === doc.id ? (
                    <div className="w-5 h-5 border-2 border-red-400 border-t-transparent rounded-full animate-spin" />
                  ) : (
                    <Trash2 className="w-5 h-5" />
                  )}
                </button>
              </div>
            </div>
          </div>
        ))}
      </div>

      {/* Confirmation Dialog */}
      {confirmDelete && (
        <div className="fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50">
          <div className="bg-gray-800 rounded-lg shadow-xl w-full max-w-md p-6 border border-gray-700">
            <div className="flex items-start gap-4 mb-4">
              <div className="p-2 bg-red-900/20 rounded-full">
                <AlertTriangle className="w-6 h-6 text-red-400" />
              </div>
              <div className="flex-1">
                <h3 className="text-lg font-semibold mb-2">Delete Document?</h3>
                <p className="text-sm text-gray-300 mb-1">
                  Are you sure you want to delete:
                </p>
                <p className="text-sm font-medium text-white mb-4">
                  "{confirmDelete.title}"
                </p>
                <p className="text-xs text-gray-400">
                  This will permanently remove the document, all its chunks, concepts, claims, and related edges. This action cannot be undone.
                </p>
              </div>
            </div>
            <div className="flex gap-3 justify-end">
              <button
                onClick={handleCancelDelete}
                className="px-4 py-2 bg-gray-700 hover:bg-gray-600 rounded text-sm transition-colors"
                type="button"
              >
                Cancel
              </button>
              <button
                onClick={handleConfirmDelete}
                className="px-4 py-2 bg-red-600 hover:bg-red-700 rounded text-sm transition-colors text-white"
                type="button"
              >
                Delete
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

