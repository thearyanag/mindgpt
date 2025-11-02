import { useEffect, useRef, useState } from 'react';
import ForceGraph2D from 'react-force-graph-2d';
import { useStore } from '../store/useStore';
import { invoke } from '@tauri-apps/api/core';

export function GraphCanvas() {
  const { graphData, setGraphData, selectedNodeId, setSelectedNodeId, setIsLoading, setStatusMessage } = useStore();
  const [graphReady, setGraphReady] = useState(false);
  const graphRef = useRef<any>(null);

  // Load graph data on mount and when selection changes
  useEffect(() => {
    loadGraph();
  }, [selectedNodeId]);

  const loadGraph = async () => {
    setIsLoading(true);
    try {
      // If a node is selected, use it as center with 2 hops to show Concepts/Claims
      // Otherwise show all nodes
      const hops = selectedNodeId ? 2 : 1;
      const data = await invoke('get_graph', { centerId: selectedNodeId || null, hops });
      const graphData = data as { nodes: any[]; edges: any[] };
      // Convert edges to links for react-force-graph
      setGraphData({
        nodes: graphData.nodes,
        links: graphData.edges.map((edge: any) => ({
          source: edge.src,
          target: edge.dst,
          ...edge,
        })),
      });
      setGraphReady(true);
      const nodeTypeCounts = graphData.nodes.reduce((acc: any, node: any) => {
        acc[node.type] = (acc[node.type] || 0) + 1;
        return acc;
      }, {});
      const typeSummary = Object.entries(nodeTypeCounts)
        .map(([type, count]) => `${count} ${type}`)
        .join(', ');
      setStatusMessage(`Loaded ${graphData.nodes.length} nodes (${typeSummary})`);
    } catch (error) {
      console.error('Failed to load graph:', error);
      setStatusMessage('Failed to load graph');
    } finally {
      setIsLoading(false);
    }
  };

  // Stabilize graph after 2 seconds
  useEffect(() => {
    if (graphReady && graphRef.current) {
      const timer = setTimeout(() => {
        graphRef.current.zoomToFit(400, 20);
      }, 2000);
      return () => clearTimeout(timer);
    }
  }, [graphReady]);

  // Node color by type
  const getNodeColor = (node: any) => {
    switch (node.type) {
      case 'Document':
        return '#3b82f6'; // blue
      case 'Chunk':
        return '#10b981'; // green
      case 'Concept':
        return '#f59e0b'; // amber
      case 'Claim':
        return '#ef4444'; // red
      case 'Note':
        return '#8b5cf6'; // purple
      default:
        return '#6b7280'; // gray
    }
  };

  // Edge color by kind
  const getEdgeColor = (edge: any) => {
    switch (edge.kind) {
      case 'SIMILAR':
        return '#60a5fa';
      case 'MENTIONS':
        return '#34d399';
      case 'SUPPORTS':
        return '#86efac';
      case 'REFUTES':
        return '#fca5a5';
      case 'DERIVED_FROM':
        return '#c084fc';
      case 'ANNOTATES':
        return '#a78bfa';
      case 'HAS_THEME':
        return '#fbbf24'; // amber/gold for themes
      default:
        return '#9ca3af';
    }
  };

  return (
    <div className="w-full h-full bg-gray-900">
      {(!graphData.nodes || graphData.nodes.length === 0) ? (
        <div className="flex items-center justify-center h-full">
          <div className="text-center">
            <p className="text-gray-400 mb-4">No graph data yet</p>
            <p className="text-sm text-gray-500">Paste a link to start building your knowledge graph</p>
          </div>
        </div>
      ) : (
        <ForceGraph2D
          ref={graphRef}
          graphData={graphData}
          nodeLabel={(node: any) => `${node.title || node.id}\nType: ${node.type}`}
          nodeColor={getNodeColor}
          nodeVal={(node: any) => {
            // Node size based on type
            switch (node.type) {
              case 'Document':
                return 8;
              case 'Concept':
                return 6;
              default:
                return 4;
            }
          }}
          linkColor={(link: any) => getEdgeColor(link)}
          linkWidth={(link: any) => (link.weight || 0.5) * 2}
          linkDirectionalArrowLength={6}
          linkDirectionalArrowRelPos={1}
          onNodeClick={(node: any) => {
            setSelectedNodeId(node.id);
          }}
          onNodeHover={(node: any) => {
            if (node) {
              // Highlight node
            }
          }}
          backgroundColor="rgb(17, 24, 39)" // gray-900
          cooldownTicks={100}
          onEngineStop={() => {
            setGraphReady(true);
          }}
        />
      )}
    </div>
  );
}

