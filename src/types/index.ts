// TypeScript types matching Rust models

export type NodeType = 'Document' | 'Chunk' | 'Concept' | 'Claim' | 'Note';

export type EdgeKind = 'SIMILAR' | 'MENTIONS' | 'SUPPORTS' | 'REFUTES' | 'DERIVED_FROM' | 'ANNOTATES';

export interface BaseNode {
  id: string;
  type: NodeType;
  created_at: number;
}

export interface DocumentNode extends BaseNode {
  type: 'Document';
  url: string;
  title: string;
  domain: string;
  source?: string;
}

export interface ChunkNode extends BaseNode {
  type: 'Chunk';
  text: string;
  position: number;
  embedding_id?: string;
  parent_document_id: string;
}

export interface ConceptNode extends BaseNode {
  type: 'Concept';
  name: string;
  concept_type: string;
  mentions: string[];
}

export interface ClaimNode extends BaseNode {
  type: 'Claim';
  statement: string;
  confidence: number;
  source_chunk_id: string;
}

export interface NoteNode extends BaseNode {
  type: 'Note';
  content: string;
  linked_node_id: string;
  file_path?: string;
}

export type Node = DocumentNode | ChunkNode | ConceptNode | ClaimNode | NoteNode;

export interface Edge {
  id: string;
  src: string;
  dst: string;
  kind: EdgeKind;
  weight?: number;
  data?: Record<string, unknown>;
  created_at: number;
  session_id?: string;
}

export interface Session {
  id: string;
  input_data: Record<string, unknown>;
  mode: 'offline' | 'online';
  created_at: number;
}

export interface Graph {
  nodes: Node[];
  edges: Edge[];
}

export interface SubgraphRequest {
  center_id: string;
  hops: number;
}

