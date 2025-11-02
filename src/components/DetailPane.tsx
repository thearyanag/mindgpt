import { useEffect, useState } from 'react';
import { useStore } from '../store/useStore';
import { invoke } from '@tauri-apps/api/core';
import ReactMarkdown from 'react-markdown';

function DebugStats({ documentId }: { documentId: string }) {
  const [stats, setStats] = useState<any>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    loadStats();
  }, [documentId]);

  const loadStats = async () => {
    setLoading(true);
    try {
      const data = await invoke('get_ingestion_stats', { documentId }) as any;
      setStats(data.document_stats || data);
    } catch (error) {
      console.error('Failed to load stats:', error);
    } finally {
      setLoading(false);
    }
  };

  if (loading) {
    return (
      <div className="text-xs text-gray-400">Loading stats...</div>
    );
  }

  if (!stats) return null;

  return (
    <div>
      <h3 className="text-sm font-medium text-gray-300 mb-2">Debug: Ingestion Stats</h3>
      <div className="bg-gray-700 rounded p-3 text-xs space-y-1">
        <div className="flex justify-between">
          <span className="text-gray-400">Chunks:</span>
          <span className="text-gray-300">{stats.chunks || 0}</span>
        </div>
        <div className="flex justify-between">
          <span className="text-gray-400">Concepts:</span>
          <span className={stats.concepts > 0 ? "text-green-400" : "text-red-400"}>
            {stats.concepts || 0}
          </span>
        </div>
        <div className="flex justify-between">
          <span className="text-gray-400">Claims:</span>
          <span className={stats.claims > 0 ? "text-green-400" : "text-red-400"}>
            {stats.claims || 0}
          </span>
        </div>
        <div className="flex justify-between">
          <span className="text-gray-400">Edges:</span>
          <span className={stats.edges > 0 ? "text-green-400" : "text-red-400"}>
            {stats.edges || 0}
          </span>
        </div>
        {stats.edges_by_kind && Object.keys(stats.edges_by_kind).length > 0 && (
          <div className="mt-2 pt-2 border-t border-gray-600">
            <div className="text-gray-400 mb-1">Edges by type:</div>
            {Object.entries(stats.edges_by_kind).map(([kind, count]: [string, any]) => (
              <div key={kind} className="flex justify-between">
                <span className="text-gray-400">{kind}:</span>
                <span className="text-gray-300">{count}</span>
              </div>
            ))}
          </div>
        )}
        {stats.edges === 0 && (
          <div className="mt-2 pt-2 border-t border-gray-600 text-yellow-400">
            ⚠️ No edges created. Check console logs during ingestion.
          </div>
        )}
      </div>
    </div>
  );
}

interface Chunk {
  id: string;
  text: string;
  text_preview: string;
  text_length: number;
  position: number;
  estimated_tokens: number;
}

export function DetailPane() {
  const { selectedNodeId, debugMode, setSelectedNodeId } = useStore();
  const [nodeData, setNodeData] = useState<any>(null);
  const [relatedEdges, setRelatedEdges] = useState<any[]>([]);
  const [chunks, setChunks] = useState<Chunk[]>([]);
  const [sourceChunk, setSourceChunk] = useState<any>(null);
  const [isLoading, setIsLoading] = useState(false);
  const [chunksLoading, setChunksLoading] = useState(false);

  useEffect(() => {
    if (selectedNodeId) {
      loadNodeDetails();
    } else {
      setNodeData(null);
      setRelatedEdges([]);
      setChunks([]);
    }
  }, [selectedNodeId]);

  useEffect(() => {
    if (debugMode && selectedNodeId && nodeData && nodeData.type === 'Document') {
      loadChunks();
    } else {
      setChunks([]);
    }
  }, [debugMode, selectedNodeId, nodeData]);

  // Load source chunk for Claim nodes
  useEffect(() => {
    if (nodeData && nodeData.type === 'Claim' && nodeData.data?.source_chunk_id) {
      loadSourceChunk(nodeData.data.source_chunk_id);
    } else {
      setSourceChunk(null);
    }
  }, [nodeData]);

  const loadNodeDetails = async () => {
    if (!selectedNodeId) return;
    
    setIsLoading(true);
    try {
      // Get graph data with 2 hops to see Concepts/Claims connected to Chunks
      const graphData = await invoke('get_graph', { centerId: selectedNodeId, hops: 2 });
      const data = graphData as { nodes: any[]; edges: any[] };
      
      const node = data.nodes.find((n: any) => n.id === selectedNodeId);
      if (node) {
        setNodeData(node);
        setRelatedEdges(data.edges || []);
      }
    } catch (error) {
      console.error('Failed to load node details:', error);
    } finally {
      setIsLoading(false);
    }
  };

  const loadChunks = async () => {
    if (!selectedNodeId || !nodeData || nodeData.type !== 'Document') return;
    
    setChunksLoading(true);
    try {
      const chunkData = await invoke('get_document_chunks', { documentId: selectedNodeId }) as {
        chunks: Chunk[];
        total_chunks: number;
        total_chars: number;
      };
      setChunks(chunkData.chunks);
    } catch (error) {
      console.error('Failed to load chunks:', error);
      setChunks([]);
    } finally {
      setChunksLoading(false);
    }
  };

  const loadSourceChunk = async (chunkId: string) => {
    try {
      const chunkNode = await invoke('get_node_by_id', { nodeId: chunkId }) as any;
      setSourceChunk(chunkNode);
    } catch (error) {
      console.error('Failed to load source chunk:', error);
      setSourceChunk(null);
    }
  };

  if (!selectedNodeId) {
    return (
      <div className="h-full flex items-center justify-center text-gray-400">
        <p>Select a node to view details</p>
      </div>
    );
  }

  if (isLoading) {
    return (
      <div className="h-full flex items-center justify-center text-gray-400">
        <p>Loading...</p>
      </div>
    );
  }

  if (!nodeData) {
    return (
      <div className="h-full flex items-center justify-center text-gray-400">
        <p>Node not found</p>
      </div>
    );
  }

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Header */}
      <div className="p-4 border-b border-gray-700">
        <h2 className="text-lg font-semibold mb-1">
          {nodeData.title || nodeData.id}
        </h2>
        <p className="text-sm text-gray-400">Type: {nodeData.type}</p>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {/* Node Data */}
        <div>
          <h3 className="text-sm font-medium text-gray-300 mb-2">Details</h3>
          <div className="bg-gray-700 rounded p-3 text-sm">
            {nodeData.type === 'Chunk' && nodeData.data?.text && (
              <div className="mb-4">
                <p className="text-gray-300 whitespace-pre-wrap">{nodeData.data.text}</p>
              </div>
            )}
            {nodeData.type === 'Document' && (
              <div className="space-y-2">
                {nodeData.data?.url && (
                  <div>
                    <span className="text-gray-400">URL: </span>
                    <a href={nodeData.data.url} className="text-blue-400 hover:underline" target="_blank" rel="noopener noreferrer">
                      {nodeData.data.url}
                    </a>
                  </div>
                )}
                {nodeData.data?.domain && (
                  <div>
                    <span className="text-gray-400">Domain: </span>
                    <span className="text-gray-300">{nodeData.data.domain}</span>
                  </div>
                )}
              </div>
            )}
            {nodeData.type === 'Concept' && (
              <div className="space-y-2">
                {nodeData.data?.name && (
                  <div>
                    <span className="text-gray-400">Name: </span>
                    <span className="text-gray-300 font-medium">{nodeData.data.name}</span>
                  </div>
                )}
                {nodeData.data?.concept_type && (
                  <div>
                    <span className="text-gray-400">Type: </span>
                    <span className="text-gray-300">{nodeData.data.concept_type}</span>
                  </div>
                )}
                {nodeData.data?.description && (
                  <div className="mt-2 pt-2 border-t border-gray-600">
                    <span className="text-gray-400">Description: </span>
                    <p className="text-gray-300 mt-1">{nodeData.data.description}</p>
                  </div>
                )}
                {nodeData.data?.mentions && Array.isArray(nodeData.data.mentions) && nodeData.data.mentions.length > 0 && (
                  <div className="mt-2 pt-2 border-t border-gray-600">
                    <span className="text-gray-400">Mentions: </span>
                    <span className="text-gray-300">{nodeData.data.mentions.length} chunk(s)</span>
                  </div>
                )}
              </div>
            )}
            {nodeData.type === 'Claim' && (
              <div className="space-y-2">
                {nodeData.data?.statement && (
                  <div>
                    <span className="text-gray-400">Statement: </span>
                    <p className="text-gray-300 mt-1">{nodeData.data.statement}</p>
                  </div>
                )}
                {nodeData.data?.confidence !== undefined && (
                  <div>
                    <span className="text-gray-400">Confidence: </span>
                    <span className="text-gray-300">{(nodeData.data.confidence * 100).toFixed(0)}%</span>
                  </div>
                )}
                {nodeData.data?.source_chunk_id && (
                  <div className="mt-2 pt-2 border-t border-gray-600">
                    <div className="mb-2">
                      <span className="text-gray-400">Source Chunk: </span>
                      {sourceChunk ? (
                        <button
                          onClick={() => setSelectedNodeId(sourceChunk.id)}
                          className="text-blue-400 hover:text-blue-300 hover:underline text-xs font-mono"
                          title="Click to view source chunk"
                        >
                          {sourceChunk.id.substring(0, 8)}...
                        </button>
                      ) : (
                        <span className="text-gray-500 text-xs font-mono">{nodeData.data.source_chunk_id.substring(0, 8)}...</span>
                      )}
                    </div>
                    {sourceChunk && sourceChunk.data?.text && (
                      <div className="mt-2 p-2 bg-gray-800 rounded border border-gray-600">
                        <div className="text-xs text-gray-400 mb-1">Preview:</div>
                        <p className="text-xs text-gray-300 line-clamp-3">
                          {sourceChunk.data.text.length > 200 
                            ? `${sourceChunk.data.text.substring(0, 200)}...` 
                            : sourceChunk.data.text}
                        </p>
                        <button
                          onClick={() => setSelectedNodeId(sourceChunk.id)}
                          className="mt-2 text-xs text-blue-400 hover:text-blue-300 hover:underline"
                        >
                          View full chunk →
                        </button>
                      </div>
                    )}
                  </div>
                )}
              </div>
            )}
            {nodeData.type === 'Note' && nodeData.data?.content && (
              <div className="prose prose-invert max-w-none">
                <ReactMarkdown>{nodeData.data.content}</ReactMarkdown>
              </div>
            )}
            {!['Chunk', 'Document', 'Concept', 'Claim', 'Note'].includes(nodeData.type) && (
              <div className="text-gray-400 text-xs">
                No details available for this node type.
              </div>
            )}
          </div>
        </div>

        {/* Debug: Chunks for Document */}
        {debugMode && nodeData.type === 'Document' && (
          <div>
            <h3 className="text-sm font-medium text-gray-300 mb-2">
              Chunks {chunksLoading && <span className="text-xs text-gray-500">(loading...)</span>}
            </h3>
            {chunks.length > 0 ? (
              <div className="space-y-2 max-h-64 overflow-y-auto">
                {chunks.map((chunk) => (
                  <div key={chunk.id} className="bg-gray-700 rounded p-3 text-sm border border-gray-600">
                    <div className="flex items-center justify-between mb-2">
                      <span className="text-xs font-semibold text-blue-400">Chunk #{chunk.position + 1}</span>
                      <span className="text-xs text-gray-400">
                        {chunk.text_length.toLocaleString()} chars • ~{chunk.estimated_tokens} tokens
                      </span>
                    </div>
                    <div className="text-xs text-gray-300 line-clamp-3">
                      {chunk.text_preview}
                    </div>
                    <div className="mt-2 text-xs text-gray-500">
                      ID: <code className="text-xs">{chunk.id.substring(0, 8)}...</code>
                    </div>
                  </div>
                ))}
                <div className="text-xs text-gray-400 pt-2 border-t border-gray-600">
                  Total: {chunks.length} chunks, {chunks.reduce((sum, c) => sum + c.text_length, 0).toLocaleString()} characters
                </div>
              </div>
            ) : !chunksLoading ? (
              <div className="text-xs text-gray-400">No chunks found for this document</div>
            ) : null}
          </div>
        )}

        {/* Related Edges */}
        {relatedEdges.length > 0 && (
          <div>
            <h3 className="text-sm font-medium text-gray-300 mb-2">
              Connections ({relatedEdges.length})
            </h3>
            <div className="space-y-2">
              {relatedEdges.map((edge: any) => (
                <div key={edge.id} className="bg-gray-700 rounded p-2 text-sm">
                  <div className="flex items-center justify-between">
                    <span className="text-gray-400">{edge.kind}</span>
                    {edge.weight && (
                      <span className="text-gray-500">{(edge.weight * 100).toFixed(0)}%</span>
                    )}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Debug: Stats for Document */}
        {debugMode && nodeData.type === 'Document' && (
          <DebugStats documentId={nodeData.id} />
        )}

        {/* Metadata */}
        <div>
          <h3 className="text-sm font-medium text-gray-300 mb-2">Metadata</h3>
          <div className="bg-gray-700 rounded p-3 text-xs text-gray-400">
            <div>ID: {nodeData.id}</div>
            {nodeData.data?.created_at && (
              <div>Created: {new Date(nodeData.data.created_at * 1000).toLocaleString()}</div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

