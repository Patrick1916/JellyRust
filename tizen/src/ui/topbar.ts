// Obere Leiste mit den Hauptbereichen. Sie gehört zu jedem Hauptbildschirm,
// damit die Pfeiltaste nach oben sie immer erreicht.

import type { Item } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { h, icon } from '../dom.ts';
import { ensureVisible } from '../focus.ts';
import { timeOfDay } from '../format.ts';
import type { IconName } from '../icons.ts';

export interface TabDef {
  id: string;
  label: string;
  icon: IconName;
  open: () => Screen;
}

/** Wird in main.ts befüllt (vermeidet zyklische Importe). */
export const tabs: { list: () => TabDef[] } = { list: () => [] };

export function viewIcon(view: Item): IconName {
  switch (view.CollectionType) {
    case 'tvshows':
      return 'tv';
    case 'boxsets':
      return 'folder';
    case 'playlists':
      return 'playlist';
    default:
      return 'movie';
  }
}

export function openTab(id: string): void {
  const def = tabs.list().find((t) => t.id === id);
  if (!def) return;
  const cur = app.top();
  if (cur && cur.tab === id && app.depth() === 1) return;
  app.resetTo(def.open());
}

export function topbar(active: string): HTMLElement {
  const items = tabs.list().map((t) =>
    h(
      'div',
      {
        class: 'tab focusable' + (t.id === active ? ' active' : ''),
        'data-tab': t.id,
        'data-scroll-top': 'true',
        onclick: () => openTab(t.id),
      },
      icon(t.icon),
      h('span', null, t.label),
    ),
  );
  const nav = h('nav', { class: 'tabs hscroll', 'data-nav': 'row', 'data-pad': '140' }, items);
  // Weich auslaufender Rand nur dort, wo noch weitere Reiter liegen
  const updateFade = () => {
    nav.classList.toggle('more-left', nav.scrollLeft > 2);
    nav.classList.toggle('more-right', nav.scrollLeft + nav.clientWidth < nav.scrollWidth - 2);
  };
  nav.addEventListener('scroll', updateFade);
  window.setTimeout(updateFade, 0);
  const user = app.user;
  const avatarUrl = user ? app.api.userImageUrl(user) : null;
  return h(
    'header',
    { class: 'topbar' },
    h('div', { class: 'brand' }, h('img', { src: 'icon.png', alt: '' }), h('span', null, 'JellyRust')),
    nav,
    h(
      'div',
      { class: 'topbar-user' },
      h('span', { class: 'clock' }, timeOfDay(new Date())),
      avatarUrl
        ? h('img', { class: 'avatar', src: avatarUrl, alt: '' })
        : h('div', { class: 'avatar' }, (user?.Name || '?').slice(0, 1).toUpperCase()),
    ),
  );
}

/** Beim Betreten eines Hauptbereichs den aktiven Reiter merken, damit
 * „nach oben“ auf ihm landet und nicht auf dem ersten. */
export function rememberActiveTab(screenEl: HTMLElement): void {
  const nav = screenEl.querySelector<HTMLElement & { _jrLast?: HTMLElement }>('.tabs');
  const active = screenEl.querySelector<HTMLElement>('.tab.active');
  if (nav && active) {
    nav._jrLast = active;
    // aktiven Reiter ins Bild holen, auch wenn er weit rechts liegt
    ensureVisible(active, false);
  }
}
