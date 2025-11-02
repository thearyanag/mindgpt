import { useState, useEffect, ReactNode } from 'react';
import { useStore } from '../store/useStore';
import { LinkInput } from './LinkInput';
import { DetailPane } from './DetailPane';
import { Settings } from './Settings';
import { KnowledgeBase } from './KnowledgeBase';
import { Network, Database } from 'lucide-react';

interface LayoutProps {
  children?: ReactNode;
}

export function Layout({ children }: LayoutProps) {
  const { mode, setMode, statusMessage, setSettingsOpen } = useStore();
  const [rightPaneWidth, setRightPaneWidth] = useState(400);
  const [isDragging, setIsDragging] = useState(false);
  const [activeTab, setActiveTab] = useState<'graph' | 'knowledge'>('graph');

  const handleMouseDown = () => {
    setIsDragging(true);
  };

  const handleMouseMove = (e: MouseEvent) => {
    if (!isDragging) return;
    const newWidth = window.innerWidth - e.clientX;
    if (newWidth > 300 && newWidth < window.innerWidth - 300) {
      setRightPaneWidth(newWidth);
    }
  };

  const handleMouseUp = () => {
    setIsDragging(false);
  };

  // Add event listeners for dragging
  useEffect(() => {
    if (isDragging) {
      window.addEventListener('mousemove', handleMouseMove as any);
      window.addEventListener('mouseup', handleMouseUp);
      return () => {
        window.removeEventListener('mousemove', handleMouseMove as any);
        window.removeEventListener('mouseup', handleMouseUp);
      };
    }
  }, [isDragging]);

  return (
    <div className="flex flex-col h-screen bg-gray-900 text-white">
      {/* Top Bar */}
      <div className="flex items-center justify-between px-4 py-2 bg-gray-800 border-b border-gray-700">
        <div className="flex items-center gap-4">
          <h1 className="text-xl font-bold">MindWeave</h1>
          <div className="flex items-center gap-2">
            <span className="text-sm text-gray-400">Mode:</span>
            <button
              onClick={() => setMode(mode === 'offline' ? 'online' : 'offline')}
              className={`px-3 py-1 rounded text-sm font-medium transition-colors ${
                mode === 'offline'
                  ? 'bg-blue-600 text-white'
                  : 'bg-gray-700 text-gray-300 hover:bg-gray-600'
              }`}
            >
              {mode === 'offline' ? 'Offline' : 'Online'}
            </button>
          </div>
        </div>
        <div className="flex items-center gap-4">
          <div className="text-sm text-gray-400">
            Cmd+K: Search • Cmd+/: Chat
          </div>
          <button
            onClick={() => setSettingsOpen(true)}
            className="px-3 py-1 text-sm bg-gray-700 hover:bg-gray-600 rounded transition-colors"
          >
            Settings
          </button>
        </div>
      </div>

      {/* Link Input */}
      <LinkInput />

      {/* Main Content Area */}
      <div className="flex-1 flex overflow-hidden">
        {/* Left Panel - Graph or Knowledge Base */}
        <div 
          className="flex-1 overflow-hidden flex flex-col"
          style={{ width: `calc(100% - ${rightPaneWidth}px)` }}
        >
          {/* Tab Selector */}
          <div className="flex items-center gap-1 px-4 py-2 bg-gray-800 border-b border-gray-700">
            <button
              onClick={() => setActiveTab('graph')}
              className={`flex items-center gap-2 px-4 py-2 rounded-t transition-colors ${
                activeTab === 'graph'
                  ? 'bg-gray-900 text-white border-b-2 border-blue-500'
                  : 'text-gray-400 hover:text-gray-300'
              }`}
            >
              <Network className="w-4 h-4" />
              <span>Graph</span>
            </button>
            <button
              onClick={() => setActiveTab('knowledge')}
              className={`flex items-center gap-2 px-4 py-2 rounded-t transition-colors ${
                activeTab === 'knowledge'
                  ? 'bg-gray-900 text-white border-b-2 border-blue-500'
                  : 'text-gray-400 hover:text-gray-300'
              }`}
            >
              <Database className="w-4 h-4" />
              <span>Knowledge Base</span>
            </button>
          </div>

          {/* Tab Content */}
          <div className="flex-1 overflow-hidden">
            {activeTab === 'graph' ? children : <KnowledgeBase />}
          </div>
        </div>

        {/* Resize Handle */}
        <div
          className="w-1 bg-gray-700 cursor-col-resize hover:bg-gray-600 transition-colors"
          onMouseDown={handleMouseDown}
        />

        {/* Right Pane */}
        <div
          className="bg-gray-800 border-l border-gray-700 overflow-hidden"
          style={{ width: `${rightPaneWidth}px` }}
        >
          <DetailPane />
        </div>
      </div>

      {/* Status Bar */}
      <div className="px-4 py-1 bg-gray-800 border-t border-gray-700 text-xs text-gray-400">
        {statusMessage}
      </div>

      {/* Settings Modal */}
      <Settings />
    </div>
  );
}

