import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { X, FileText } from 'lucide-react';

interface Chunk {
  id: string;
  text: string;
  text_preview: string;
  text_length: number;
  position: number;
  estimated_tokens: number;
}

interface ChunkData {
  document_id: string;
  chunks: Chunk[];
  total_chunks: number;
  total_chars: number;
}

export function ChunkInspector({ documentId, onClose }: { documentId: string | null; onClose: () => void }) {
  const [chunkData, setChunkData] = useState<ChunkData | null>(null);
  const [loading, setLoading] = useState(false);
  const [selectedChunk, setSelectedChunk] = useState<Chunk | null>(null);

  useEffect(() => {
    if (documentId) {
      loadChunks();
    }
  }, [documentId]);

  const loadChunks = async () => {
    if (!documentId) return;
    
    setLoading(true);
    try {
      const data = await invoke('get_document_chunks', { documentId }) as ChunkData;
      setChunkData(data);
    } catch (error) {
      console.error('Failed to load chunks:', error);
    } finally {
      setLoading(false);
    }
  };

  if (!documentId) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div className="w-full max-w-4xl max-h-[90vh] bg-gray-800 border border-gray-700 rounded-lg shadow-xl flex flex-col overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-gray-700">
          <div className="flex items-center gap-2">
            <FileText className="w-5 h-5" />
            <h2 className="text-xl font-semibold">Chunk Inspector</h2>
          </div>
          <button
            onClick={onClose}
            className="p-1 hover:bg-gray-700 rounded transition-colors"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-hidden flex">
          {/* Chunk List */}
          <div className="w-1/3 border-r border-gray-700 overflow-y-auto p-4">
            {loading ? (
              <div className="text-gray-400">Loading chunks...</div>
            ) : chunkData ? (
              <>
                <div className="mb-4 p-3 bg-gray-700 rounded">
                  <div className="text-sm text-gray-300">
                    <div>Total Chunks: <span className="font-semibold">{chunkData.total_chunks}</span></div>
                    <div>Total Characters: <span className="font-semibold">{chunkData.total_chars.toLocaleString()}</span></div>
                    <div>Avg Chunk Size: <span className="font-semibold">{Math.round(chunkData.total_chars / chunkData.total_chunks)} chars</span></div>
                  </div>
                </div>
                <div className="space-y-2">
                  {chunkData.chunks.map((chunk) => (
                    <button
                      key={chunk.id}
                      onClick={() => setSelectedChunk(chunk)}
                      className={`w-full text-left p-3 rounded border transition-colors ${
                        selectedChunk?.id === chunk.id
                          ? 'bg-blue-600 border-blue-500'
                          : 'bg-gray-700 border-gray-600 hover:bg-gray-600'
                      }`}
                    >
                      <div className="text-xs text-gray-400 mb-1">Chunk #{chunk.position + 1}</div>
                      <div className="text-sm mb-2 line-clamp-2">{chunk.text_preview}</div>
                      <div className="text-xs text-gray-400">
                        {chunk.text_length.toLocaleString()} chars • ~{chunk.estimated_tokens} tokens
                      </div>
                    </button>
                  ))}
                </div>
              </>
            ) : (
              <div className="text-gray-400">No chunks found</div>
            )}
          </div>

          {/* Chunk Detail */}
          <div className="flex-1 overflow-y-auto p-6">
            {selectedChunk ? (
              <div>
                <div className="mb-4 pb-4 border-b border-gray-700">
                  <h3 className="text-lg font-semibold mb-2">Chunk #{selectedChunk.position + 1}</h3>
                  <div className="text-sm text-gray-400 space-y-1">
                    <div>Length: {selectedChunk.text_length.toLocaleString()} characters</div>
                    <div>Estimated Tokens: ~{selectedChunk.estimated_tokens}</div>
                    <div>Chunk ID: <code className="text-xs">{selectedChunk.id}</code></div>
                  </div>
                </div>
                <div className="bg-gray-900 rounded p-4">
                  <pre className="whitespace-pre-wrap text-sm text-gray-200 font-mono">
                    {selectedChunk.text}
                  </pre>
                </div>
              </div>
            ) : (
              <div className="flex items-center justify-center h-full text-gray-400">
                Select a chunk to view its content
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

