import { create } from 'zustand';

interface AppState {
  mode: 'offline' | 'online';
  setMode: (mode: 'offline' | 'online') => void;
  
  selectedNodeId: string | null;
  setSelectedNodeId: (id: string | null) => void;
  
  graphData: {
    nodes: any[];
    links: any[];
  };
  setGraphData: (data: { nodes: any[]; links: any[] }) => void;
  
  isLoading: boolean;
  setIsLoading: (loading: boolean) => void;
  
  statusMessage: string;
  setStatusMessage: (message: string) => void;
  
  settingsOpen: boolean;
  setSettingsOpen: (open: boolean) => void;
  
  debugMode: boolean;
  setDebugMode: (debug: boolean) => void;
}

export const useStore = create<AppState>((set) => ({
  mode: 'offline',
  setMode: (mode) => set({ mode }),
  
  selectedNodeId: null,
  setSelectedNodeId: (id) => set({ selectedNodeId: id }),
  
  graphData: { nodes: [], links: [] },
  setGraphData: (data) => set({ graphData: data }),
  
  isLoading: false,
  setIsLoading: (loading) => set({ isLoading: loading }),
  
  statusMessage: 'Ready',
  setStatusMessage: (message) => set({ statusMessage: message }),
  
  settingsOpen: false,
  setSettingsOpen: (open) => set({ settingsOpen: open }),
  
  debugMode: false,
  setDebugMode: (debug) => set({ debugMode: debug }),
}));

