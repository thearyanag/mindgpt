import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useStore } from '../store/useStore';
import { Undo2, RotateCw, X, CheckCircle2, AlertCircle } from 'lucide-react';

interface Toast {
  id: string;
  message: string;
  type: 'success' | 'error' | 'info';
}

export function ActionBar() {
  const { setGraphData, setStatusMessage } = useStore();
  const [isUndoing, setIsUndoing] = useState(false);
  const [isRegenerating, setIsRegenerating] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);

  const showToast = (message: string, type: 'success' | 'error' | 'info' = 'info') => {
    const id = Date.now().toString();
    setToasts((prev) => [...prev, { id, message, type }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 5000);
  };

  const handleUndo = async () => {
    setIsUndoing(true);
    try {
      const result = await invoke('undo_last') as {
        edges_deleted: number;
        nodes_deleted: number;
        embeddings_deleted: number;
        message: string;
      };

      showToast(result.message, 'success');
      setStatusMessage(result.message);

      // Reload graph data
      const graphData = await invoke('get_graph', { centerId: null, hops: 1 });
      const data = graphData as { nodes: any[]; edges: any[] };
      setGraphData({
        nodes: data.nodes,
        links: data.edges.map((edge: any) => ({
          source: edge.src,
          target: edge.dst,
          ...edge,
        })),
      });
    } catch (error) {
      const errorMsg = error instanceof Error ? error.message : String(error);
      showToast(`Failed to undo: ${errorMsg}`, 'error');
      setStatusMessage(`Error: ${errorMsg}`);
    } finally {
      setIsUndoing(false);
    }
  };

  const handleRegenerate = async () => {
    setIsRegenerating(true);
    try {
      const { mode } = useStore.getState();
      const result = await invoke('regenerate_last', { mode }) as string;
      
      showToast(result, 'success');
      setStatusMessage(result);

      // Reload graph data
      const graphData = await invoke('get_graph', { centerId: null, hops: 1 });
      const data = graphData as { nodes: any[]; edges: any[] };
      setGraphData({
        nodes: data.nodes,
        links: data.edges.map((edge: any) => ({
          source: edge.src,
          target: edge.dst,
          ...edge,
        })),
      });
    } catch (error) {
      const errorMsg = error instanceof Error ? error.message : String(error);
      showToast(`Failed to regenerate: ${errorMsg}`, 'error');
      setStatusMessage(`Error: ${errorMsg}`);
    } finally {
      setIsRegenerating(false);
    }
  };

  return (
    <>
      <div className="fixed bottom-4 left-1/2 transform -translate-x-1/2 z-40">
        <div className="flex gap-2 bg-gray-800 border border-gray-700 rounded-lg shadow-lg p-2">
          <button
            onClick={handleUndo}
            disabled={isUndoing || isRegenerating}
            className="px-4 py-2 bg-gray-700 hover:bg-gray-600 rounded transition-colors disabled:opacity-50 disabled:cursor-not-allowed flex items-center gap-2"
            title="Undo last ingestion (Cmd+Z)"
          >
            <Undo2 className="w-4 h-4" />
            {isUndoing ? 'Undoing...' : 'Undo'}
          </button>
          <button
            onClick={handleRegenerate}
            disabled={isUndoing || isRegenerating}
            className="px-4 py-2 bg-gray-700 hover:bg-gray-600 rounded transition-colors disabled:opacity-50 disabled:cursor-not-allowed flex items-center gap-2"
            title="Regenerate last ingestion with current settings"
          >
            <RotateCw className={`w-4 h-4 ${isRegenerating ? 'animate-spin' : ''}`} />
            {isRegenerating ? 'Regenerating...' : 'Regenerate'}
          </button>
        </div>
      </div>

      {/* Toast Notifications */}
      <div className="fixed top-4 right-4 z-50 space-y-2">
        {toasts.map((toast) => (
          <div
            key={toast.id}
            className={`flex items-center gap-2 px-4 py-3 rounded-lg shadow-lg border min-w-[300px] ${
              toast.type === 'success'
                ? 'bg-green-900 border-green-700 text-green-100'
                : toast.type === 'error'
                ? 'bg-red-900 border-red-700 text-red-100'
                : 'bg-blue-900 border-blue-700 text-blue-100'
            }`}
          >
            {toast.type === 'success' && <CheckCircle2 className="w-5 h-5 flex-shrink-0" />}
            {toast.type === 'error' && <AlertCircle className="w-5 h-5 flex-shrink-0" />}
            {toast.type === 'info' && <AlertCircle className="w-5 h-5 flex-shrink-0" />}
            <span className="flex-1 text-sm">{toast.message}</span>
            <button
              onClick={() => setToasts((prev) => prev.filter((t) => t.id !== toast.id))}
              className="ml-2 hover:opacity-70"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        ))}
      </div>
    </>
  );
}

