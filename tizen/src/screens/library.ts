// Raster aller Titel einer Bibliothek, Sammlung oder Person, mit Sortierung
// und Filter. Lädt beim Herunterblättern automatisch nach.

import type { Item, Person } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { button, clear, h } from '../dom.ts';
import { openItem } from '../nav.ts';
import { card, type CardEl, type CardKind } from '../ui/cards.ts';
import { menu } from '../ui/dialog.ts';
import { rememberActiveTab, topbar } from '../ui/topbar.ts';

export interface LibraryOptions {
  /** Bibliothek als Hauptbereich der oberen Leiste. */
  view?: Item;
  /** Sammlung oder Ordner. */
  parent?: Item;
  person?: Person;
  /** Mit dem Filter „Ungesehen“ starten (aus der Übersicht übernommen). */
  unplayed?: boolean;
}

interface SortDef {
  label: string;
  by: string;
  order: 'Ascending' | 'Descending';
}

const SORTS: SortDef[] = [
  { label: 'Name (A–Z)', by: 'SortName', order: 'Ascending' },
  { label: 'Zuletzt hinzugefügt', by: 'DateCreated,SortName', order: 'Descending' },
  { label: 'Erscheinungsjahr', by: 'PremiereDate,ProductionYear,SortName', order: 'Descending' },
  { label: 'Bewertung', by: 'CommunityRating,SortName', order: 'Descending' },
  { label: 'Zufällig', by: 'Random', order: 'Ascending' },
];

const UNPLAYED = { label: 'Ungesehen', filters: 'IsUnplayed' };
const FILTERS = [
  { label: 'Alle', filters: '' },
  UNPLAYED,
  { label: 'Angefangen', filters: 'IsResumable' },
  { label: 'Favoriten', filters: 'IsFavorite' },
];

const PAGE = 120;

export function libraryScreen(opts: LibraryOptions): Screen {
  const title = opts.view?.Name || opts.parent?.Name || opts.person?.Name || '';
  const grid = h('div', { class: 'grid', 'data-nav': 'grid' });
  const countEl = h('span', { class: 'lib-count' });
  let sort = opts.person ? SORTS[2] : SORTS[0];
  let filter = opts.unplayed ? UNPLAYED : FILTERS[0];
  const sortBtn = button('Sortierung: ' + sort.label, chooseSort, { icon: 'filter' });
  const filterBtn = button('Anzeigen: ' + filter.label, chooseFilter, { icon: 'check' });
  const toolbar = h('div', { class: 'lib-toolbar', 'data-nav': 'row', 'data-scroll-top': 'true' }, sortBtn, filterBtn);

  const head = h(
    'div',
    { class: 'lib-head' },
    opts.person?.PrimaryImageTag
      ? h('img', {
          class: 'lib-person',
          src: app.api.imageUrl(opts.person.Id, 'Primary', opts.person.PrimaryImageTag, { h: 200 }),
          alt: '',
        })
      : null,
    h('h1', null, title),
    countEl,
    toolbar,
  );
  const page = h('div', { class: 'lib-page vscroll', 'data-pad': '140' }, head, grid);
  const el = h('div', { class: 'library' + (opts.view ? ' with-topbar' : '') }, opts.view ? topbar('view-' + opts.view.Id) : null, page);

  let total = 0;
  let loadedCount = 0;
  let loading = false;
  let generation = 0;
  let started = false;
  let everLoaded = false;
  let opened: Item | null = null;

  function query(start: number) {
    const q: Record<string, string | number | boolean | undefined> = {
      sortBy: sort.by,
      sortOrder: sort.order,
      startIndex: start,
      limit: PAGE,
      filters: filter.filters || undefined,
      recursive: true,
    };
    if (opts.person) {
      q.personIds = opts.person.Id;
      q.includeItemTypes = 'Movie,Series';
    } else if (opts.view) {
      q.parentId = opts.view.Id;
      switch (opts.view.CollectionType) {
        case 'movies':
          q.includeItemTypes = 'Movie';
          break;
        case 'tvshows':
          q.includeItemTypes = 'Series';
          break;
        case 'boxsets':
          q.includeItemTypes = 'BoxSet';
          break;
        default:
          q.recursive = false;
      }
    } else if (opts.parent) {
      q.parentId = opts.parent.Id;
      q.recursive = false;
      if (opts.parent.Type === 'BoxSet') {
        q.sortBy = sort === SORTS[0] ? 'ProductionYear,SortName' : sort.by;
        q.sortOrder = sort === SORTS[0] ? 'Ascending' : sort.order;
      }
      if (opts.parent.Type === 'Playlist') {
        delete q.sortBy;
        delete q.sortOrder;
      }
    }
    return q;
  }

  function kindFor(it: Item): CardKind {
    if (it.Type === 'Episode' || it.Type === 'Video') return 'thumb';
    return 'poster';
  }

  async function loadMore(reset = false): Promise<void> {
    if (loading && !reset) return;
    if (reset) {
      generation++;
      loadedCount = 0;
      total = 0;
      clear(grid);
      grid.appendChild(h('div', { class: 'loading' }, h('div', { class: 'spinner' })));
    } else if (loadedCount >= total) return;
    const gen = generation;
    const initial = reset && !everLoaded;
    loading = true;
    try {
      const r = await app.api.items(query(loadedCount));
      if (gen !== generation) return;
      if (reset) clear(grid);
      everLoaded = true;
      total = r.TotalRecordCount;
      loadedCount += r.Items.length;
      countEl.textContent = total === 1 ? '1 Titel' : `${total} Titel`;
      for (const it of r.Items) grid.appendChild(card(it, kindFor(it), open));
      if (!total) grid.appendChild(h('div', { class: 'empty' }, 'Hier gibt es nichts mit dieser Auswahl.'));
      if (reset && app.top() === screen && !app.topLayer()) {
        const first = grid.querySelector<HTMLElement>('.focusable');
        // Beim Öffnen auf die erste Karte; nach Sortieren/Filtern bleibt der Fokus am Knopf
        if (first && (initial || !(app.focus.current && toolbar.contains(app.focus.current)))) {
          app.focus.focus(first, false);
        }
      }
    } catch (e) {
      app.toast((e as Error).message);
    } finally {
      if (gen === generation) loading = false;
    }
  }

  // Nachladen, sobald der Fokus in die letzten Reihen kommt
  grid.addEventListener('jrfocus', (e) => {
    const cards = grid.children;
    const idx = Array.prototype.indexOf.call(cards, e.target);
    if (idx >= 0 && idx > cards.length - 22) loadMore().catch(() => undefined);
  });

  function open(item: Item): void {
    opened = item;
    openItem(item, filter === UNPLAYED);
  }

  /** Bei „Ungesehen“ verschwindet, was inzwischen gesehen ist. */
  async function dropOpened(): Promise<void> {
    const item = opened;
    opened = null;
    if (!item || filter !== UNPLAYED) return;
    const gen = generation;
    // Der Server braucht nach der Wiedergabe einen Moment.
    await new Promise((r) => setTimeout(r, 600));
    const now = await app.api.item(item.Id);
    if (gen !== generation || !now.UserData?.Played) return;
    const el = Array.from(grid.children).find((c) => (c as CardEl)._item?.Id === item.Id) as HTMLElement | undefined;
    if (!el) return;
    const next = (el.nextElementSibling || el.previousElementSibling) as HTMLElement | null;
    const focused = app.focus.current === el;
    el.remove();
    total--;
    loadedCount--;
    countEl.textContent = total === 1 ? '1 Titel' : `${total} Titel`;
    if (!next) grid.appendChild(h('div', { class: 'empty' }, 'Hier gibt es nichts mit dieser Auswahl.'));
    if (focused && app.top() === screen) app.focus.focus(next || filterBtn, false);
  }

  function chooseSort(): void {
    menu(
      'Sortierung',
      SORTS.map((s) => ({
        label: s.label,
        checked: s === sort,
        action: () => {
          sort = s;
          sortBtn.querySelector('.label')!.textContent = 'Sortierung: ' + s.label;
          loadMore(true);
        },
      })),
    );
  }

  function chooseFilter(): void {
    menu(
      'Anzeigen',
      FILTERS.map((f) => ({
        label: f.label,
        checked: f === filter,
        action: () => {
          filter = f;
          filterBtn.querySelector('.label')!.textContent = 'Anzeigen: ' + f.label;
          loadMore(true);
        },
      })),
    );
  }

  const screen: Screen = {
    el,
    tab: opts.view ? 'view-' + opts.view.Id : undefined,
    show() {
      if (opts.view) rememberActiveTab(el);
      if (!started) {
        started = true;
        loadMore(true);
      } else dropOpened().catch(() => undefined);
    },
  };
  return screen;
}
