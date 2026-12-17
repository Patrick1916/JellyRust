// Suche mit eigener Bildschirmtastatur: links Buchstaben, rechts Ergebnisse.
// Gesucht wird schon während der Eingabe. Folgen werden nicht vorgeschlagen,
// nur ganze Serien, Filme und Personen.

import type { Item } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { clear, h, icon } from '../dom.ts';
import { openItem, openPerson } from '../nav.ts';
import { card, personCard, row } from '../ui/cards.ts';
import { rememberActiveTab, topbar } from '../ui/topbar.ts';

const KEYS = 'abcdefghijklmnopqrstuvwxyzäöüß1234567890'.split('');

export function searchScreen(): Screen {
  let query = '';
  let timer = 0;
  let generation = 0;
  const queryEl = h('div', { class: 'search-query' });
  const results = h('div', { class: 'search-results vscroll', 'data-pad': '100' });

  function setQuery(q: string): void {
    query = q;
    clear(queryEl);
    queryEl.append(icon('search'), h('span', { class: query ? '' : 'placeholder' }, query || 'Titel oder Person suchen'), h('span', { class: 'caret' }));
    clearTimeout(timer);
    timer = window.setTimeout(run, 350);
  }

  const keyEls = KEYS.map((k) => h('div', { class: 'key focusable', onclick: () => setQuery(query + k) }, k === 'ß' ? k : k.toUpperCase()));
  const special = [
    h('div', { class: 'key wide focusable', onclick: () => setQuery(query + ' ') }, 'Leerzeichen'),
    h('div', { class: 'key focusable', onclick: () => setQuery(query.slice(0, -1)) }, icon('arrow-back')),
    h('div', { class: 'key focusable', onclick: () => setQuery('') }, icon('close')),
  ];
  keyEls[0].dataset.autofocus = 'true';
  const keyboard = h('div', { class: 'keyboard', 'data-nav': 'grid' }, keyEls, special);
  const el = h(
    'div',
    { class: 'search with-topbar' },
    topbar('search'),
    h('div', { class: 'search-body' }, h('div', { class: 'search-left' }, queryEl, keyboard), results),
  );
  setQuery('');

  async function run(): Promise<void> {
    const q = query.trim();
    const gen = ++generation;
    if (q.length < 2) {
      clear(results);
      results.appendChild(h('div', { class: 'search-hint' }, 'Mit den Pfeiltasten Buchstaben wählen und OK drücken.'));
      return;
    }
    const [titles, people] = await Promise.all([
      app.api.search(q, 'Movie,Series,BoxSet', 40),
      app.api.searchPeople(q, 20).catch(() => ({ Items: [] as Item[] })),
    ]);
    if (gen !== generation) return;
    clear(results);
    const movies = titles.Items.filter((i) => i.Type === 'Movie');
    const series = titles.Items.filter((i) => i.Type === 'Series');
    const sets = titles.Items.filter((i) => i.Type === 'BoxSet');
    if (movies.length) results.appendChild(row('Filme', movies.map((i) => card(i, 'poster', openItem)), 'poster'));
    if (series.length) results.appendChild(row('Serien', series.map((i) => card(i, 'poster', openItem)), 'poster'));
    if (sets.length) results.appendChild(row('Sammlungen', sets.map((i) => card(i, 'poster', openItem)), 'poster'));
    if (people.Items.length)
      results.appendChild(
        row(
          'Personen',
          people.Items.map((p) => personCard({ Id: p.Id, Name: p.Name, PrimaryImageTag: p.ImageTags?.Primary }, openPerson)),
          'people',
        ),
      );
    if (!results.children.length) results.appendChild(h('div', { class: 'search-hint' }, `Nichts gefunden für „${q}“.`));
  }

  return {
    el,
    tab: 'search',
    show() {
      rememberActiveTab(el);
    },
    onChar(ch) {
      setQuery(query + ch);
      return true;
    },
  };
}
