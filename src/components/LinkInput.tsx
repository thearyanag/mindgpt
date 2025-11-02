import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useStore } from '../store/useStore';

export function LinkInput() {
  const [url, setUrl] = useState('');
  const [isLoading, setIsLoading] = useState(false);
  const { setIsLoading: setGlobalLoading, setStatusMessage, setGraphData } = useStore();

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!url.trim()) return;

    setIsLoading(true);
    setGlobalLoading(true);
    setStatusMessage('Ingesting link...');

    try {
      const result = await invoke('ingest_link', { url: url.trim() });
      setStatusMessage(result as string);
      setUrl('');

      // Reload graph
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
      console.error('Failed to ingest link:', error);
      setStatusMessage(`Error: ${error}`);
    } finally {
      setIsLoading(false);
      setGlobalLoading(false);
    }
  };

  return (
    <form onSubmit={handleSubmit} className="flex gap-2 p-4 bg-gray-800 border-b border-gray-700">
      <input
        type="url"
        value={url}
        onChange={(e) => setUrl(e.target.value)}
        placeholder="Paste a URL to ingest..."
        className="flex-1 px-4 py-2 bg-gray-700 text-white rounded border border-gray-600 focus:outline-none focus:border-blue-500"
        disabled={isLoading}
      />
      <button
        type="submit"
        disabled={isLoading || !url.trim()}
        className="px-6 py-2 bg-blue-600 text-white rounded hover:bg-blue-700 disabled:opacity-50 disabled:cursor-not-allowed"
      >
        {isLoading ? 'Ingesting...' : 'Ingest'}
      </button>
    </form>
  );
}

