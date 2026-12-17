// Einstieg: Anmeldung prüfen, Tasten verteilen, Hauptbereiche festlegen.

import type { User } from './api.ts';
import { app } from './app.ts';
import { h } from './dom.ts';
import { timeOfDay } from './format.ts';
import { actionFor, isArrow } from './keys.ts';
import { playItem } from './nav.ts';
import { exitApp, isTizen, registerKeys } from './platform.ts';
import { favoritesScreen } from './screens/favorites.ts';
import { homeScreen } from './screens/home.ts';
import { libraryScreen } from './screens/library.ts';
import { loginScreen } from './screens/login.ts';
import { searchScreen } from './screens/search.ts';
import { settingsScreen } from './screens/settings.ts';
import { loadAccount } from './store.ts';
import type { CardEl } from './ui/cards.ts';
import { confirmDialog } from './ui/dialog.ts';
import { openTab, tabs, viewIcon } from './ui/topbar.ts';

const LIBRARY_TYPES = ['movies', 'tvshows', 'boxsets', 'homevideos', 'mixed', 'playlists', undefined, ''];

tabs.list = () => [
  { id: 'home', label: 'Start', icon: 'home', open: homeScreen },
  { id: 'search', label: 'Suche', icon: 'search', open: searchScreen },
  ...app.views
    .filter((v) => LIBRARY_TYPES.indexOf(v.CollectionType) >= 0)
    .map((v) => ({ id: 'view-' + v.Id, label: v.Name, icon: viewIcon(v), open: () => libraryScreen({ view: v }) })),
  { id: 'favorites', label: 'Favoriten', icon: 'favorite', open: favoritesScreen },
  { id: 'settings', label: 'Einstellungen', icon: 'settings', open: () => settingsScreen(logout) },
];

function showLogin(): void {
  app.resetTo(loginScreen(onLoggedIn));
}

async function onLoggedIn(server: string, serverName: string, token: string, user: User): Promise<void> {
  app.setAccount({ server, serverName, token, userId: user.Id, userName: user.Name }, user);
  await enter();
}

async function enter(): Promise<void> {
  try {
    const [user, views] = await Promise.all([app.api.currentUser(), app.api.views()]);
    app.user = user;
    app.views = views.Items;
    app.resetTo(homeScreen());
  } catch (e) {
    const status = (e as { status?: number }).status;
    if (status === 401) {
      app.setAccount(null);
      showLogin();
      app.toast('Bitte neu anmelden.');
    } else {
      showOffline((e as Error).message);
    }
  }
}

function showOffline(msg: string): void {
  const retry = h('button', { class: 'btn primary focusable', onclick: () => enter() }, h('span', { class: 'label' }, 'Erneut versuchen'));
  const other = h('button', { class: 'btn focusable', onclick: () => logout() }, h('span', { class: 'label' }, 'Anderen Server wählen'));
  app.resetTo({
    el: h(
      'div',
      { class: 'offline' },
      h('h1', null, 'Server nicht erreichbar'),
      h('p', null, msg),
      h('div', { class: 'dialog-buttons', 'data-nav': 'row' }, retry, other),
    ),
  });
}

async function logout(): Promise<void> {
  try {
    await app.api.logout();
  } catch {
    // abmelden geht auch ohne Server
  }
  app.setAccount(null);
  app.views = [];
  showLogin();
}

function confirmExit(): void {
  confirmDialog('JellyRust beenden?', '', [
    { label: 'Weiter schauen' },
    { label: 'Beenden', primary: true, action: exitApp },
  ]);
}

function onBack(): void {
  const top = app.top();
  if (!top) return;
  if (app.depth() > 1) {
    app.pop();
    return;
  }
  if (top.tab) {
    // Erst zur Leiste, dann zur Startseite, dann beenden
    const cur = app.focus.current;
    const active = top.el.querySelector<HTMLElement>('.tab.active');
    if (active && cur && !cur.classList.contains('tab')) {
      app.focus.focus(active);
      return;
    }
    if (top.tab !== 'home') {
      openTab('home');
      return;
    }
  }
  if (isTizen) confirmExit();
}

function inTextField(): HTMLInputElement | null {
  const a = document.activeElement;
  return a && a.tagName === 'INPUT' ? (a as HTMLInputElement) : null;
}

document.addEventListener('keydown', (e) => {
  const field = inTextField();
  const action = actionFor(e, !!field);

  // Textfeld mit offener Bildschirmtastatur
  if (field) {
    if (action === 'up' || action === 'down') {
      field.blur();
    } else if (action === 'back' || action === 'imeCancel' || action === 'imeDone' || action === 'enter') {
      field.blur();
      e.preventDefault();
      return;
    } else {
      return; // Buchstaben, Links/Rechts im Text
    }
  }

  const layer = app.topLayer();
  const screen = app.top();

  if (!action) {
    const ch = e.key && e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey ? e.key.toLowerCase() : null;
    if (ch && /^[a-z0-9äöüß ]$/.test(ch) && !layer && screen?.onChar?.(ch)) e.preventDefault();
    return;
  }
  e.preventDefault();

  if (layer) {
    if (layer.onKey?.(action, e)) return;
    if (action === 'back') {
      app.closeLayer(layer);
      return;
    }
  } else if (screen?.onKey?.(action, e)) {
    return;
  }

  if (isArrow(action)) {
    app.focus.move(action);
    return;
  }
  const cur = app.focus.current;
  switch (action) {
    case 'enter':
      if (!cur) return;
      if (cur.tagName === 'INPUT') (cur as HTMLInputElement).focus();
      else cur.click();
      return;
    case 'back':
      if (!layer) onBack();
      return;
    case 'play':
    case 'playpause': {
      const item = (cur as CardEl | null)?._item;
      if (item && !layer) playItem(item);
      return;
    }
  }
});

// Zeiger der Fernbedienung oder Maus: Element unter dem Zeiger fokussieren
document.addEventListener('mouseover', (e) => {
  const t = (e.target as HTMLElement).closest<HTMLElement>('.focusable');
  if (t && app.focus.getRoot().contains(t) && t !== app.focus.current) app.focus.focus(t);
});

function tickClock(): void {
  const now = timeOfDay(new Date());
  document.querySelectorAll('.clock').forEach((c) => (c.textContent = now));
}

function boot(): void {
  registerKeys();
  app.mount(document.getElementById('app')!);
  tickClock();
  setInterval(tickClock, 15000);
  new MutationObserver(() => tickClock()).observe(document.getElementById('app')!, { childList: true });
  const acc = loadAccount();
  if (acc) {
    app.setAccount(acc);
    enter();
  } else {
    showLogin();
  }
}

boot();
