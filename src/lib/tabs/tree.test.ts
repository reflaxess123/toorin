import { describe, expect, test } from 'vitest';
import {
  collectLeaves,
  firstLeaf,
  removeLeaf,
  replaceLeaf,
  setRatio,
  type PaneNode
} from './tree';

const leaf = (id: string): PaneNode => ({ kind: 'leaf', id });

describe('pane tree', () => {
  test('firstLeaf on a single leaf', () => {
    expect(firstLeaf(leaf('a'))).toEqual({ kind: 'leaf', id: 'a' });
  });

  test('firstLeaf descends into first child', () => {
    const root: PaneNode = {
      kind: 'split',
      id: 's',
      direction: 'h',
      ratio: 0.5,
      first: leaf('a'),
      second: leaf('b')
    };
    expect(firstLeaf(root)).toEqual({ kind: 'leaf', id: 'a' });
  });

  test('collectLeaves visits both subtrees in order', () => {
    const root: PaneNode = {
      kind: 'split',
      id: 's',
      direction: 'h',
      ratio: 0.5,
      first: {
        kind: 'split',
        id: 's2',
        direction: 'v',
        ratio: 0.5,
        first: leaf('a'),
        second: leaf('b')
      },
      second: leaf('c')
    };
    expect(collectLeaves(root).map((l) => l.id)).toEqual(['a', 'b', 'c']);
  });

  test('replaceLeaf swaps a leaf preserving siblings', () => {
    const root: PaneNode = {
      kind: 'split',
      id: 's',
      direction: 'h',
      ratio: 0.5,
      first: leaf('a'),
      second: leaf('b')
    };
    const out = replaceLeaf(root, 'a', leaf('a2'));
    expect(collectLeaves(out).map((l) => l.id)).toEqual(['a2', 'b']);
  });

  test('removeLeaf collapses the remaining sibling up', () => {
    const root: PaneNode = {
      kind: 'split',
      id: 's',
      direction: 'h',
      ratio: 0.5,
      first: leaf('a'),
      second: leaf('b')
    };
    expect(removeLeaf(root, 'a')).toEqual({ kind: 'leaf', id: 'b' });
  });

  test('removeLeaf returns null when the only leaf is gone', () => {
    expect(removeLeaf(leaf('a'), 'a')).toBeNull();
  });

  test('setRatio updates the matching split only', () => {
    const root: PaneNode = {
      kind: 'split',
      id: 's-outer',
      direction: 'h',
      ratio: 0.5,
      first: leaf('a'),
      second: {
        kind: 'split',
        id: 's-inner',
        direction: 'v',
        ratio: 0.5,
        first: leaf('b'),
        second: leaf('c')
      }
    };
    const out = setRatio(root, 's-inner', 0.8);
    expect(out.kind).toBe('split');
    if (out.kind !== 'split') throw new Error('expected split');
    expect(out.ratio).toBe(0.5);
    expect(out.second.kind).toBe('split');
    if (out.second.kind !== 'split') throw new Error('expected split');
    expect(out.second.ratio).toBe(0.8);
  });
});
