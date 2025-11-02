import { useState, useEffect } from 'react';
import { Command } from 'cmdk';
import { invoke } from '@tauri-apps/api/core';
import { useStore } from '../store/useStore';

export function CommandPalette() {
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState('');
  const [results, setResults] = useState<any[]>([]);
  const { setSelectedNodeId, setStatusMessage } = useStore();

  // Cmd+K to open
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.key === 'k' && (e.metaKey || e.ctrlKey)) {
        e.preventDefault();
        setOpen((open) => !open);
      }
      if (e.key === 'Escape') {
        setOpen(false);
      }
    };

    document.addEventListener('keydown', down);
    return () => document.removeEventListener('keydown', down);
  }, []);

  // Search nodes when search changes
  useEffect(() => {
    if (search.length > 0) {
      searchNodes();
    } else {
      setResults([]);
    }
  }, [search]);

  const searchNodes = async () => {
    try {
      const data = await invoke('search_nodes', { query: search, limit: 10 });
      const nodes = (data as any).nodes || [];
      console.log('Search results:', nodes.length, nodes);
      setResults(nodes);
    } catch (error) {
      console.error('Search failed:', error);
      setResults([]);
    }
  };

  const handleSelect = (node: any) => {
    setSelectedNodeId(node.id);
    setOpen(false);
    setSearch('');
    setStatusMessage(`Selected: ${node.title || node.id}`);
  };

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center pt-[20vh]">
      <div className="fixed inset-0 bg-black/50" onClick={() => setOpen(false)} />
      <Command 
        className="relative z-50 w-full max-w-2xl bg-gray-800 border border-gray-700 rounded-lg shadow-xl overflow-hidden"
        shouldFilter={false}
      >
        <Command.Input
          value={search}
          onValueChange={setSearch}
          placeholder="Search nodes... (Cmd+K)"
          className="w-full px-4 py-3 bg-transparent text-white placeholder-gray-400 outline-none border-b border-gray-700"
          autoFocus
        />
        <Command.List className="max-h-96 overflow-y-auto p-2">
          {results.length === 0 && search.length > 0 && (
            <Command.Empty className="py-6 text-center text-gray-400">
              No results found.
            </Command.Empty>
          )}
          {search.length === 0 && (
            <Command.Empty className="py-6 text-center text-gray-400">
              Start typing to search...
            </Command.Empty>
          )}
          {results.length > 0 && (
            <Command.Group heading={`Nodes (${results.length})`}>
              {results.map((node) => (
                <Command.Item
                  key={node.id}
                  value={`${node.title || node.id} ${node.type}`}
                  onSelect={() => handleSelect(node)}
                  className="px-4 py-2 rounded cursor-pointer hover:bg-gray-700 text-white"
                >
                  <div>
                    <div className="font-medium">{node.title || node.id}</div>
                    <div className="text-sm text-gray-400">{node.type}</div>
                  </div>
                </Command.Item>
              ))}
            </Command.Group>
          )}
        </Command.List>
      </Command>
    </div>
  );
}

