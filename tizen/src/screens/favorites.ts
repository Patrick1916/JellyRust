// Favoriten, nach Bibliotheken getrennt (Filme, Serien ...), dazu Folgen.

import type { Item } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { clear, h } from '../dom.ts';
import { openItem } from '../nav.ts';
import { card, row } from '../ui/cards.ts';
import { rememberActiveTab, topbar } from '../ui/topbar.ts';

export function favoritesScreen(): Screen {
  const rows = h('div', { class: 'page-rows vscroll', 'data-pad': '120' });
  const el = h('div', { class: 'favorites with-topbar' }, topbar('favorites'), rows);

  async function load(): Promise<void> {
    const views = app.views.filter((v) => ['movies', 'tvshows', 'boxsets', 'homevideos', 'mixed', undefined].indexOf(v.CollectionType) >= 0);
    const typeFor = (v: Item) =>
      v.CollectionType === 'movies' ? 'Movie' : v.CollectionType === 'tvshows' ? 'Series' : v.CollectionType === 'boxsets' ? 'BoxSet' : undefined;
    const [episodes, ...perView] = await Promise.all([
      app.api.items({ filters: 'IsFavorite', recursive: true, includeItemTypes: 'Episode', sortBy: 'SeriesSortName,SortName', limit: 60 }),
      ...views.map((v) =>
        app.api.items({ filters: 'IsFavorite', recursive: true, parentId: v.Id, includeItemTypes: typeFor(v), sortBy: 'SortName', limit: 100 }),
      ),
    ]);
    clear(rows);
    rows.appendChild(h('h1', { class: 'page-title' }, 'Favoriten'));
    let any = false;
    views.forEach((v, i) => {
      const items = perView[i].Items.filter((it) => it.Type !== 'Episode');
      if (!items.length) return;
      any = true;
      rows.appendChild(row(v.Name, items.map((it) => card(it, 'poster', openItem)), 'poster'));
    });
    if (episodes.Items.length) {
      any = true;
      rows.appendChild(row('Folgen', episodes.Items.map((it) => card(it, 'thumb', openItem)), 'thumb'));
    }
    if (!any) rows.appendChild(h('div', { class: 'empty' }, 'Noch keine Favoriten. Auf einer Detailseite „Zu Favoriten“ wählen.'));
    rows.appendChild(h('div', { class: 'row-spacer small' }));
  }

  return {
    el,
    tab: 'favorites',
    show() {
      rememberActiveTab(el);
      rows.appendChild(h('div', { class: 'loading' }, h('div', { class: 'spinner' })));
      load().catch((e) => app.toast((e as Error).message));
    },
  };
}
