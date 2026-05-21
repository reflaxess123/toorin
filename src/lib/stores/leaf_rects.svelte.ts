type Rect = { x: number; y: number; w: number; h: number };

type ObserverEntry = { ro: ResizeObserver; update: () => void };

class LeafRectsStore {
  rects = $state<Record<string, Rect>>({});

  private container: HTMLElement | null = null;
  private observers = new Map<string, ObserverEntry>();

  setContainer(el: HTMLElement | null) {
    this.container = el;
    for (const { update } of this.observers.values()) update();
  }

  register(leafId: string, el: HTMLElement): () => void {
    // Defensive dedupe: a fast remount (HMR, route rebuild) can call register
    // twice for the same leaf without the previous unregister firing first.
    // The previous register's `window.resize` listener must be removed too —
    // disposing only the ResizeObserver leaves the resize handler attached
    // forever.
    const existing = this.observers.get(leafId);
    if (existing) {
      existing.ro.disconnect();
      window.removeEventListener('resize', existing.update);
    }

    const update = () => {
      if (!this.container) return;
      const c = this.container.getBoundingClientRect();
      const r = el.getBoundingClientRect();
      this.rects[leafId] = {
        x: r.left - c.left,
        y: r.top - c.top,
        w: r.width,
        h: r.height
      };
    };
    update();

    const ro = new ResizeObserver(update);
    ro.observe(el);
    if (this.container) ro.observe(this.container);

    window.addEventListener('resize', update);

    this.observers.set(leafId, { ro, update });

    return () => {
      ro.disconnect();
      window.removeEventListener('resize', update);
      this.observers.delete(leafId);
      delete this.rects[leafId];
    };
  }
}

export const leafRects = new LeafRectsStore();
