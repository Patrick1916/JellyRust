// Startseite: oben Infos zum gewählten Titel über dessen Hintergrundbild,
// darunter Reihen (Weiterschauen, Nächste Folgen, Neu in ...).

import type { Item } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { clear, h } from '../dom.ts';
import { openItem } from '../nav.ts';
import { card, row, type CardEl, type CardKind } from '../ui/cards.ts';
import { hero, type Hero } from '../ui/hero.ts';
import { rememberActiveTab, topbar } from '../ui/topbar.ts';

interface RowDef {
  key: string;
  title: string;
  kind: CardKind;
  items: Item[];
}

const HOME_VIEW_TYPES = ['movies', 'tvshows', 'homevideos', 'boxsets', 'mixed', undefined, ''];

export function homeScreen(): Screen {
  const rowsEl = h('div', { class: 'home-rows vscroll', 'data-align': 'anchor', 'data-anchor-top': '0' });
  const heroUi: Hero = hero();
  const el = h('div', { class: 'home' }, heroUi.bg, topbar('home'), heroUi.el, rowsEl);
  let loadedAt = 0;
  let firstItem: Item | null = null;

  el.addEventListener('jrfocus', (e) => {
    const t = e.target as CardEl;
    if (t._item) heroUi.set(t._item);
    else if (t.classList.contains('tab') && firstItem) heroUi.set(firstItem);
  });

  async function load(): Promise<void> {
    const api = app.api;
    const views = app.views.filter((v) => HOME_VIEW_TYPES.indexOf(v.CollectionType) >= 0);
    const [resume, nextUp, ...latest] = await Promise.all([
      api.resume(20).catch(() => ({ Items: [] as Item[] })),
      api.nextUp(20).catch(() => ({ Items: [] as Item[] })),
      ...views.map((v) => api.latest(v.Id, 24).catch(() => [] as Item[])),
    ]);
    const defs: RowDef[] = [];
    if (resume.Items.length) defs.push({ key: 'resume', title: 'Weiterschauen', kind: 'thumb', items: resume.Items });
    // Folgen, die schon unter „Weiterschauen“ stehen, nicht doppelt zeigen
    const resumeSeries = new Set(resume.Items.map((i) => i.SeriesId).filter(Boolean));
    const next = nextUp.Items.filter((i) => !resumeSeries.has(i.SeriesId));
    if (next.length) defs.push({ key: 'next', title: 'Nächste Folgen', kind: 'thumb', items: next });
    views.forEach((v, i) => {
      if (latest[i].length) defs.push({ key: 'latest-' + v.Id, title: 'Neu in ' + v.Name, kind: 'poster', items: latest[i] });
    });
    render(defs, !loadedAt);
    loadedAt = Date.now();
  }

  function render(defs: RowDef[], initial: boolean): void {
    // Fokus über das Neuzeichnen hinweg behalten
    const cur = app.focus.current as CardEl | null;
    const curKey = cur && rowsEl.contains(cur) ? cur.dataset.key : null;
    const curRow = cur && rowsEl.contains(cur) ? cur.closest<HTMLElement>('.row')?.dataset.row : null;
    clear(rowsEl);
    if (!defs.length) {
      rowsEl.appendChild(
        h('div', { class: 'empty' }, 'Noch nichts zu sehen. Sobald deine Bibliotheken Inhalte haben, erscheinen sie hier.'),
      );
      return;
    }
    for (const d of defs) {
      const cards = d.items.map((it) => {
        const c = card(it, d.kind, openItem);
        c.dataset.key = d.key + ':' + it.Id;
        return c;
      });
      const r = row(d.title, cards, d.kind);
      r.dataset.row = d.key;
      rowsEl.appendChild(r);
    }
    rowsEl.appendChild(h('div', { class: 'row-spacer' }));
    firstItem = defs[0].items[0] || null;
    if (cur && rowsEl.contains(cur)) return;
    if (initial || curKey || curRow || app.focus.current === null || !app.focus.current.isConnected) {
      const again =
        (curKey && rowsEl.querySelector<HTMLElement>(`[data-key="${curKey}"]`)) ||
        (curRow && rowsEl.querySelector<HTMLElement>(`[data-row="${curRow}"] .focusable`)) ||
        rowsEl.querySelector<HTMLElement>('.focusable');
      if (again && !app.topLayer() && app.top() === screen) app.focus.focus(again, false);
    }
    if (firstItem && !(app.focus.current as CardEl | null)?._item) heroUi.set(firstItem);
  }

  const screen: Screen = {
    el,
    tab: 'home',
    show() {
      rememberActiveTab(el);
      if (!loadedAt) {
        rowsEl.appendChild(h('div', { class: 'loading' }, h('div', { class: 'spinner' })));
        load().catch((e) => app.toast((e as Error).message));
      } else if (Date.now() - loadedAt > 5000) {
        // Nach dem Abspielen „Weiterschauen“ auffrischen
        load().catch(() => undefined);
      }
    },
  };
  return screen;
}
