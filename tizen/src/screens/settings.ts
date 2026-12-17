// Einstellungen: nur Dinge, die das Abspielen auf dem Fernseher betreffen.
// Server-Einstellungen bleiben auf der Jellyfin-Website.

import { APP_VERSION } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { clear, h, icon } from '../dom.ts';
import { confirmDialog, menu } from '../ui/dialog.ts';
import { rememberActiveTab, topbar } from '../ui/topbar.ts';

export const BITRATES = [
  { label: 'Automatisch (beste Qualität)', value: 0 },
  { label: '40 Mbit/s', value: 40_000_000 },
  { label: '20 Mbit/s', value: 20_000_000 },
  { label: '10 Mbit/s', value: 10_000_000 },
  { label: '4 Mbit/s', value: 4_000_000 },
  { label: '1,5 Mbit/s', value: 1_500_000 },
];

export function settingsScreen(onLogout: () => void): Screen {
  const list = h('div', { class: 'settings-list', 'data-nav': 'column', 'data-nav-edge': 'leave' });
  const el = h(
    'div',
    { class: 'settings with-topbar' },
    topbar('settings'),
    h('div', { class: 'settings-page vscroll', 'data-pad': '120' }, h('h1', { class: 'page-title' }, 'Einstellungen'), list),
  );

  function entry(label: string, value: string, onClick?: () => void, toggle?: boolean): HTMLElement {
    return h(
      'div',
      { class: 'setting' + (onClick ? ' focusable' : ''), onclick: onClick },
      h('span', { class: 'setting-label' }, label),
      toggle === undefined
        ? h('span', { class: 'setting-value' }, value)
        : h('span', { class: 'switch' + (toggle ? ' on' : '') }, h('span', { class: 'knob' })),
    );
  }

  function render(): void {
    const keep = app.focus.current?.dataset.key;
    clear(list);
    const acc = app.account!;
    const add = (key: string, e: HTMLElement) => {
      e.dataset.key = key;
      list.appendChild(e);
    };
    list.appendChild(h('h2', { class: 'settings-group' }, 'Wiedergabe'));
    add(
      'autoplay',
      entry('Nächste Folge automatisch abspielen', '', async () => {
        await app.setAutoplay(!app.autoplay);
        render();
      }, app.autoplay),
    );
    list.appendChild(h('div', { class: 'setting-note' }, 'Gilt für dein ganzes Jellyfin-Konto, also auch am PC.'));
    add(
      'skipintro',
      entry('Intro automatisch überspringen', '', () => {
        app.setPrefs({ autoSkipIntro: !app.prefs.autoSkipIntro });
        render();
      }, app.prefs.autoSkipIntro),
    );
    const br = BITRATES.find((b) => b.value === app.prefs.maxBitrate) || BITRATES[0];
    add(
      'bitrate',
      entry('Maximale Qualität beim Streamen', br.label, () =>
        menu(
          'Maximale Qualität',
          BITRATES.map((b) => ({
            label: b.label,
            checked: b.value === app.prefs.maxBitrate,
            action: () => {
              app.setPrefs({ maxBitrate: b.value });
              render();
            },
          })),
        ),
      ),
    );
    list.appendChild(h('h2', { class: 'settings-group' }, 'Konto'));
    add('server', entry('Server', `${acc.serverName} (${acc.server})`));
    add('user', entry('Angemeldet als', acc.userName));
    add(
      'logout',
      entry('Abmelden', '', () =>
        confirmDialog('Abmelden?', 'Danach meldest du dich mit Benutzername und Passwort oder Quick Connect neu an.', [
          { label: 'Abbrechen' },
          { label: 'Abmelden', primary: true, action: onLogout },
        ]),
      ),
    );
    list.appendChild(h('h2', { class: 'settings-group' }, 'Über JellyRust'));
    list.appendChild(
      h(
        'div',
        { class: 'about' },
        h('img', { src: 'icon.png', alt: '' }),
        h(
          'div',
          null,
          h('div', { class: 'about-name' }, 'JellyRust für Samsung-Fernseher'),
          h('div', { class: 'about-version' }, 'Version ' + APP_VERSION),
          h('div', { class: 'about-love' }, 'Mit ', h('span', { class: 'heart' }, icon('favorite')), ' und viel Glitzer programmiert. Liebe ist Liebe.'),
          h('div', { class: 'about-link' }, 'github.com/Patrick1916/JellyRust'),
        ),
      ),
    );
    const again = keep && list.querySelector<HTMLElement>(`[data-key="${keep}"]`);
    if (again && app.top() === screen && !app.topLayer()) app.focus.focus(again, false);
  }

  const screen: Screen = {
    el,
    tab: 'settings',
    show() {
      rememberActiveTab(el);
      render();
    },
  };
  // Gleich befüllen, damit der Fokus beim Öffnen im Inhalt landet
  render();
  return screen;
}
