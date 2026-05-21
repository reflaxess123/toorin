/**
 * Pure tree operations for the pane tree. All functions return new nodes —
 * no mutation. Tests can hit these directly without touching Svelte state.
 */

export type LeafNode = {
  kind: 'leaf';
  id: string;
};

export type SplitNode = {
  kind: 'split';
  id: string;
  direction: 'h' | 'v';
  ratio: number;
  first: PaneNode;
  second: PaneNode;
};

export type PaneNode = LeafNode | SplitNode;

export function firstLeaf(node: PaneNode): LeafNode {
  return node.kind === 'leaf' ? node : firstLeaf(node.first);
}

export function collectLeaves(node: PaneNode): LeafNode[] {
  if (node.kind === 'leaf') return [node];
  return [...collectLeaves(node.first), ...collectLeaves(node.second)];
}

export function replaceLeaf(node: PaneNode, leafId: string, replacement: PaneNode): PaneNode {
  if (node.kind === 'leaf') {
    return node.id === leafId ? replacement : node;
  }
  return {
    ...node,
    first: replaceLeaf(node.first, leafId, replacement),
    second: replaceLeaf(node.second, leafId, replacement)
  };
}

export function removeLeaf(node: PaneNode, leafId: string): PaneNode | null {
  if (node.kind === 'leaf') {
    return node.id === leafId ? null : node;
  }
  const f = removeLeaf(node.first, leafId);
  const s = removeLeaf(node.second, leafId);
  if (f === null) return s;
  if (s === null) return f;
  return { ...node, first: f, second: s };
}

export function setRatio(node: PaneNode, splitId: string, ratio: number): PaneNode {
  if (node.kind === 'leaf') return node;
  if (node.id === splitId) {
    return { ...node, ratio };
  }
  return {
    ...node,
    first: setRatio(node.first, splitId, ratio),
    second: setRatio(node.second, splitId, ratio)
  };
}
