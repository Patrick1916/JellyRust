// Fokus-Steuerung mit den Pfeiltasten.
//
// Jedes bedienbare Element trägt die Klasse `focusable`. Die Pfeiltasten
// suchen das nächste Element in Pfeilrichtung (räumlich). Reihen
// (`data-nav="row"`) bewegen sich links/rechts strikt der Reihe nach und
// merken sich das zuletzt gewählte Element: Wer aus einer Reihe nach oben
// geht und zurückkommt, landet wieder auf derselben Karte.

export type Dir = 'up' | 'down' | 'left' | 'right';

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * Index des besten Ziels in Richtung `dir`, sonst -1.
 *
 * Bevorzugt Kandidaten, die sich quer zur Richtung mit dem Ausgangspunkt
 * überdecken (z. B. die Karte direkt darunter), danach den kürzesten Weg.
 */
export function pickNext(from: Box, candidates: Box[], dir: Dir): number {
  const fcx = (from.left + from.right) / 2;
  const fcy = (from.top + from.bottom) / 2;
  let best = -1;
  let bestScore = Infinity;
  candidates.forEach((c, i) => {
    const cx = (c.left + c.right) / 2;
    const cy = (c.top + c.bottom) / 2;
    let primary: number;
    let secondary: number;
    let align: number;
    switch (dir) {
      case 'down':
        if (cy <= fcy + 1 || c.top < from.top + 1) return;
        primary = Math.max(0, c.top - from.bottom);
        secondary = Math.max(0, c.left - from.right, from.left - c.right);
        align = Math.abs(c.left - from.left);
        break;
      case 'up':
        if (cy >= fcy - 1 || c.bottom > from.bottom - 1) return;
        primary = Math.max(0, from.top - c.bottom);
        secondary = Math.max(0, c.left - from.right, from.left - c.right);
        align = Math.abs(c.left - from.left);
        break;
      case 'right':
        if (cx <= fcx + 1 || c.left < from.left + 1) return;
        primary = Math.max(0, c.left - from.right);
        secondary = Math.max(0, c.top - from.bottom, from.top - c.bottom);
        align = Math.abs(cy - fcy);
        break;
      case 'left':
        if (cx >= fcx - 1 || c.right > from.right - 1) return;
        primary = Math.max(0, from.left - c.right);
        secondary = Math.max(0, c.top - from.bottom, from.top - c.bottom);
        align = Math.abs(cy - fcy);
        break;
    }
    const score = primary + secondary * 4 + align * 0.02 + (secondary > 0 ? 10000 : 0);
    if (score < bestScore) {
      bestScore = score;
      best = i;
    }
  });
  return best;
}

type Memo = HTMLElement & { _jrLast?: HTMLElement };

function visible(el: HTMLElement): boolean {
  if (el.classList.contains('disabled')) return false;
  if (el.offsetWidth === 0 && el.offsetHeight === 0) return false;
  return !el.closest('.hidden');
}

export class FocusManager {
  private root: HTMLElement = document.body;
  current: HTMLElement | null = null;

  /** Fokusbereich setzen (Bildschirm oder Dialog). */
  setRoot(root: HTMLElement, initial?: HTMLElement | null): void {
    this.root = root;
    const start = initial && initial.isConnected && visible(initial) ? initial : this.first();
    if (start) this.focus(start, false);
    else this.clear();
  }

  getRoot(): HTMLElement {
    return this.root;
  }

  first(): HTMLElement | null {
    const pref = this.root.querySelector<HTMLElement>('.focusable[data-autofocus]');
    if (pref && visible(pref)) return pref;
    const all = this.focusables();
    // Hauptbereich zuerst; sonst der aktive Reiter statt immer „Start“
    return (
      all.find((e) => !e.closest('.topbar')) ||
      all.find((e) => e.classList.contains('tab') && e.classList.contains('active')) ||
      all[0] ||
      null
    );
  }

  focusables(): HTMLElement[] {
    return Array.from(this.root.querySelectorAll<HTMLElement>('.focusable')).filter(visible);
  }

  clear(): void {
    this.current?.classList.remove('focused');
    this.current = null;
  }

  focus(el: HTMLElement, smooth = true): void {
    if (this.current && this.current !== el) {
      this.current.classList.remove('focused');
      if (document.activeElement === this.current) this.current.blur();
    }
    this.current = el;
    el.classList.add('focused');
    const group = el.closest<Memo>('[data-nav]');
    if (group) group._jrLast = el;
    ensureVisible(el, smooth);
    el.dispatchEvent(new CustomEvent('jrfocus', { bubbles: true }));
  }

  /** Fokus ist verloren gegangen (Element entfernt): neu setzen. */
  repair(): void {
    if (!this.current || !this.current.isConnected || !visible(this.current) || !this.root.contains(this.current)) {
      const f = this.first();
      if (f) this.focus(f, false);
      else this.clear();
    }
  }

  move(dir: Dir): boolean {
    this.repair();
    const cur = this.current;
    if (!cur) return false;

    // Ausdrückliches Ziel, z. B. data-nav-up="#tabs"
    const explicit = cur.getAttribute('data-nav-' + dir);
    if (explicit) {
      const t = this.root.querySelector<HTMLElement>(explicit);
      if (t) {
        const target = t.classList.contains('focusable') ? t : this.entryOf(t);
        if (target) {
          this.focus(target);
          return true;
        }
      }
    }

    const group = cur.closest<HTMLElement>('[data-nav]');
    if (group && group.dataset.nav === 'row' && (dir === 'left' || dir === 'right')) {
      const items = Array.from(group.querySelectorAll<HTMLElement>('.focusable')).filter(visible);
      const i = items.indexOf(cur);
      const next = items[dir === 'left' ? i - 1 : i + 1];
      if (next) {
        this.focus(next);
        return true;
      }
      if (group.dataset.navEdge !== 'leave') return false;
    }
    if (group && group.dataset.nav === 'column' && (dir === 'up' || dir === 'down')) {
      const items = Array.from(group.querySelectorAll<HTMLElement>('.focusable')).filter(visible);
      const i = items.indexOf(cur);
      const next = items[dir === 'up' ? i - 1 : i + 1];
      if (next) {
        this.focus(next);
        return true;
      }
      if (group.dataset.navEdge !== 'leave') return false;
    }

    const all = this.focusables().filter((e) => e !== cur);
    const from = cur.getBoundingClientRect();
    const idx = pickNext(
      from,
      all.map((e) => e.getBoundingClientRect()),
      dir,
    );
    if (idx < 0) return false;
    let target = all[idx];
    const tg = target.closest<Memo>('[data-nav]');
    if (tg && tg !== group && tg.dataset.navMemory !== 'off') {
      const last = tg._jrLast;
      if (last && last.isConnected && visible(last) && tg.contains(last)) target = last;
    }
    this.focus(target);
    return true;
  }

  private entryOf(container: HTMLElement): HTMLElement | null {
    const last = (container as Memo)._jrLast;
    if (last && last.isConnected && visible(last)) return last;
    return Array.from(container.querySelectorAll<HTMLElement>('.focusable')).find(visible) || null;
  }
}

/** Scrollt waagerechte Reihen und die Seite so, dass `el` sichtbar ist. */
export function ensureVisible(el: HTMLElement, smooth = true): void {
  const behavior: ScrollBehavior = smooth ? 'smooth' : 'auto';
  let node: HTMLElement | null = el.parentElement;
  while (node && node !== document.body) {
    if (node.classList.contains('hscroll')) {
      const pad = Number(node.dataset.pad || 64);
      const left = offsetWithin(el, node).left;
      const right = left + el.offsetWidth;
      let target = node.scrollLeft;
      if (left - pad < node.scrollLeft) target = Math.max(0, left - pad);
      else if (right + pad > node.scrollLeft + node.clientWidth) target = right + pad - node.clientWidth;
      if (target !== node.scrollLeft) scrollTo(node, { left: target, behavior });
    } else if (node.classList.contains('vscroll')) {
      const anchor = el.closest<HTMLElement>('[data-scroll-anchor]');
      const ref = anchor && node.contains(anchor) ? anchor : el;
      const top = offsetWithin(ref, node).top;
      const pad = Number(node.dataset.pad || 120);
      let target = node.scrollTop;
      if (anchor && node.dataset.align === 'anchor') {
        target = Math.max(0, top - Number(node.dataset.anchorTop || 0));
      } else if (top - pad < node.scrollTop) {
        target = Math.max(0, top - pad);
      } else if (top + ref.offsetHeight + pad > node.scrollTop + node.clientHeight) {
        target = top + ref.offsetHeight + pad - node.clientHeight;
      }
      if (el.dataset.scrollTop === 'true') target = 0;
      if (Math.abs(target - node.scrollTop) > 1) scrollTo(node, { top: target, behavior });
    }
    node = node.parentElement;
  }
}

function scrollTo(node: HTMLElement, opts: ScrollToOptions): void {
  if (typeof node.scrollTo === 'function') node.scrollTo(opts);
  else {
    if (opts.left !== undefined) node.scrollLeft = opts.left;
    if (opts.top !== undefined) node.scrollTop = opts.top;
  }
}

function offsetWithin(el: HTMLElement, ancestor: HTMLElement): { left: number; top: number } {
  const a = ancestor.getBoundingClientRect();
  const e = el.getBoundingClientRect();
  return { left: e.left - a.left + ancestor.scrollLeft, top: e.top - a.top + ancestor.scrollTop };
}
