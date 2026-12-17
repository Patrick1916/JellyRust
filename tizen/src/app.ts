// Zentraler Zustand und Bildschirm-Stapel der App.

import type { Action } from './keys.ts';
import { Jellyfin, type Item, type User } from './api.ts';
import { FocusManager } from './focus.ts';
import { loadPrefs, savePrefs, saveAccount, type Account, type Prefs } from './store.ts';
import { h } from './dom.ts';

export interface Screen {
  el: HTMLElement;
  /** Hauptbereich der oberen Leiste (Start, Suche, Bibliotheken ...). */
  tab?: string;
  /** Video läuft dahinter: Seitenhintergrund durchsichtig machen. */
  transparent?: boolean;
  lastFocus?: HTMLElement | null;
  show?(): void;
  hide?(): void;
  destroy?(): void;
  /** Eigene Tastenbehandlung; true = erledigt. */
  onKey?(a: Action, e: KeyboardEvent): boolean;
  /** Buchstabe von einer angeschlossenen Tastatur. */
  onChar?(ch: string): boolean;
}

export interface Layer {
  el: HTMLElement;
  lastFocus?: HTMLElement | null;
  onKey?(a: Action, e: KeyboardEvent): boolean;
  onClose?(): void;
}

class App {
  api: Jellyfin = new Jellyfin('');
  account: Account | null = null;
  user: User | null = null;
  views: Item[] = [];
  prefs: Prefs = loadPrefs();
  readonly focus = new FocusManager();
  private stack: Screen[] = [];
  private layers: Layer[] = [];
  private screensEl!: HTMLElement;
  private layersEl!: HTMLElement;
  private toastEl!: HTMLElement;
  private toastTimer = 0;
  /** Wird von main.ts gesetzt, um die Startseite zu bauen. */
  homeFactory: () => Screen = () => {
    throw new Error('homeFactory fehlt');
  };
  loginFactory: () => Screen = () => {
    throw new Error('loginFactory fehlt');
  };

  mount(root: HTMLElement): void {
    this.screensEl = h('div', { id: 'screens' });
    this.layersEl = h('div', { id: 'layers' });
    this.toastEl = h('div', { id: 'toast', class: 'toast' });
    root.append(this.screensEl, this.layersEl, this.toastEl);
  }

  setAccount(account: Account | null, user: User | null = null): void {
    this.account = account;
    this.user = user;
    saveAccount(account);
    this.api = account ? new Jellyfin(account.server, account.token, account.userId) : new Jellyfin('');
  }

  setPrefs(p: Partial<Prefs>): void {
    this.prefs = { ...this.prefs, ...p };
    savePrefs(this.prefs);
  }

  /** Automatisch nächste Folge: gilt fürs ganze Konto, liegt auf dem Server. */
  get autoplay(): boolean {
    return this.user?.Configuration?.EnableNextEpisodeAutoPlay !== false;
  }

  async setAutoplay(on: boolean): Promise<void> {
    if (!this.user) return;
    const cfg = { ...(this.user.Configuration || {}), EnableNextEpisodeAutoPlay: on };
    this.user.Configuration = cfg;
    try {
      await this.api.saveUserConfiguration(cfg);
    } catch {
      this.toast('Einstellung konnte nicht auf dem Server gespeichert werden.');
    }
  }

  top(): Screen | undefined {
    return this.stack[this.stack.length - 1];
  }

  depth(): number {
    return this.stack.length;
  }

  push(s: Screen): void {
    const prev = this.top();
    if (prev) {
      prev.lastFocus = this.focus.current;
      prev.hide?.();
      prev.el.classList.add('hidden');
    }
    this.stack.push(s);
    s.el.classList.add('screen');
    this.screensEl.appendChild(s.el);
    this.activate(s);
  }

  /** Obersten Bildschirm ersetzen (z. B. Wechsel zwischen Bereichen der Leiste). */
  replace(s: Screen): void {
    const old = this.stack.pop();
    if (old) this.dispose(old);
    this.push(s);
  }

  /** Alles schließen und mit `s` neu anfangen. */
  resetTo(s: Screen): void {
    this.closeLayers();
    while (this.stack.length) this.dispose(this.stack.pop()!);
    this.push(s);
  }

  pop(): void {
    if (this.stack.length <= 1) return;
    this.dispose(this.stack.pop()!);
    const s = this.top()!;
    s.el.classList.remove('hidden');
    this.activate(s);
  }

  private activate(s: Screen): void {
    document.body.classList.toggle('transparent', !!s.transparent);
    if (!this.layers.length) this.focus.setRoot(s.el, s.lastFocus);
    s.show?.();
  }

  private dispose(s: Screen): void {
    s.hide?.();
    s.destroy?.();
    s.el.remove();
  }

  // ---- Ebenen (Dialoge, Menüs) über dem Bildschirm ----

  openLayer(layer: Layer): void {
    const below = this.layers[this.layers.length - 1];
    if (below) below.lastFocus = this.focus.current;
    else {
      const s = this.top();
      if (s) s.lastFocus = this.focus.current;
    }
    this.layers.push(layer);
    this.layersEl.appendChild(layer.el);
    this.focus.setRoot(layer.el, layer.lastFocus);
  }

  closeLayer(layer?: Layer): void {
    const l = layer || this.layers[this.layers.length - 1];
    if (!l) return;
    const i = this.layers.indexOf(l);
    if (i < 0) return;
    this.layers.splice(i, 1);
    l.el.remove();
    l.onClose?.();
    const below = this.layers[this.layers.length - 1];
    if (below) this.focus.setRoot(below.el, below.lastFocus);
    else {
      const s = this.top();
      if (s) this.focus.setRoot(s.el, s.lastFocus);
    }
  }

  closeLayers(): void {
    while (this.layers.length) this.closeLayer();
  }

  topLayer(): Layer | undefined {
    return this.layers[this.layers.length - 1];
  }

  toast(msg: string, ms = 3500): void {
    this.toastEl.textContent = msg;
    this.toastEl.classList.add('show');
    clearTimeout(this.toastTimer);
    this.toastTimer = window.setTimeout(() => this.toastEl.classList.remove('show'), ms);
  }
}

export const app = new App();
