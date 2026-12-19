// Anmeldung: erst Serveradresse, dann Quick Connect (Code am Handy oder PC
// bestätigen, ganz ohne Tippen auf der Fernbedienung) oder Benutzer/Passwort.
// Beim Start sucht die App die eingebauten Adressen (servers.ts) und die zuletzt
// benutzte selbst ab und springt bei Erfolg direkt zur Anmeldung.

import { ApiError, Jellyfin, normalizeServerUrl, type User } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { button, clear, h } from '../dom.ts';
import { candidateServers, firstReachable, PROBE_TIMEOUT_MS } from '../servers.ts';
import { lastServer, saveLastServer } from '../store.ts';

export function loginScreen(onLoggedIn: (server: string, serverName: string, token: string, user: User) => void): Screen {
  const body = h('div', { class: 'login-body' });
  const el = h(
    'div',
    { class: 'login' },
    h('div', { class: 'login-brand' }, h('img', { src: 'icon.png', alt: '' }), h('span', null, 'JellyRust')),
    body,
  );
  let qcTimer = 0;
  let qcGeneration = 0;

  function stopQuickConnect(): void {
    qcGeneration++;
    clearTimeout(qcTimer);
  }

  function input(placeholder: string, value = '', type = 'text'): HTMLInputElement {
    return h('input', {
      class: 'input focusable',
      type,
      placeholder,
      value,
      autocomplete: 'off',
      autocapitalize: 'off',
      spellcheck: false,
    }) as HTMLInputElement;
  }

  let searchGeneration = 0;

  /** Bekannte Adressen gleichzeitig anfragen; ohne Antwort zur Eingabe. */
  async function searchStep(): Promise<void> {
    const urls = candidateServers(lastServer(), undefined, normalizeServerUrl);
    if (!urls.length) {
      serverStep();
      return;
    }
    const gen = ++searchGeneration;
    clear(body);
    const manual = button('Adresse selbst eingeben', () => serverStep(), { icon: 'keyboard' });
    body.append(
      h('h1', null, 'Willkommen'),
      h('div', { class: 'login-search' }, h('div', { class: 'spinner' }), h('p', { class: 'login-hint' }, 'Suche deinen Jellyfin-Server ...')),
      h('div', { class: 'login-form', 'data-nav': 'column' }, manual),
    );
    app.focus.setRoot(el, manual);
    const found = await firstReachable(urls, (url) => new Jellyfin(url).publicInfo(PROBE_TIMEOUT_MS));
    if (gen !== searchGeneration) return; // inzwischen selbst eingegeben
    searchGeneration++;
    if (found) {
      saveLastServer(found.url);
      userStep(found.url, found.info.ServerName || found.url);
    } else {
      serverStep();
    }
  }

  function serverStep(error = ''): void {
    searchGeneration++;
    stopQuickConnect();
    clear(body);
    const addr = input('z. B. 192.168.178.20:8096', lastServer());
    const status = h('div', { class: 'login-error' }, error);
    const connect = async () => {
      status.textContent = 'Verbinde ...';
      status.classList.remove('error');
      try {
        const url = normalizeServerUrl(addr.value);
        const api = new Jellyfin(url);
        const info = await api.publicInfo();
        saveLastServer(url);
        userStep(url, info.ServerName || url);
      } catch (e) {
        status.textContent = (e as Error).message || 'Server nicht erreichbar.';
        status.classList.add('error');
      }
    };
    addr.addEventListener('keydown', (e) => {
      if (e.keyCode === 13 || e.keyCode === 65376) {
        e.stopPropagation();
        addr.blur();
        connect();
      }
    });
    body.append(
      h('h1', null, 'Willkommen'),
      h('p', { class: 'login-hint' }, 'Gib die Adresse deines Jellyfin-Servers ein. OK öffnet die Tastatur.'),
      h('div', { class: 'login-form', 'data-nav': 'column' }, addr, button('Verbinden', connect, { primary: true, icon: 'forward' })),
      status,
    );
    app.focus.setRoot(el, addr);
  }

  function userStep(server: string, serverName: string): void {
    clear(body);
    const api = new Jellyfin(server);
    const qcBox = h('div', { class: 'qc-box' }, h('div', { class: 'spinner' }));
    const user = input('Benutzername');
    const pass = input('Passwort', '', 'password');
    const status = h('div', { class: 'login-error' });
    const usersRow = h('div', { class: 'public-users', 'data-nav': 'row' });

    const doLogin = async () => {
      status.textContent = 'Melde an ...';
      try {
        const r = await api.authenticate(user.value.trim(), pass.value);
        stopQuickConnect();
        onLoggedIn(server, serverName, r.AccessToken, r.User);
      } catch (e) {
        status.textContent =
          e instanceof ApiError && e.status === 401 ? 'Benutzername oder Passwort stimmt nicht.' : (e as Error).message;
      }
    };
    for (const i of [user, pass]) {
      i.addEventListener('keydown', (e) => {
        if (e.keyCode === 13 || e.keyCode === 65376) {
          e.stopPropagation();
          i.blur();
          if (i === user) app.focus.focus(pass);
          else doLogin();
        }
      });
    }

    body.append(
      h('h1', null, 'Anmelden bei ' + serverName),
      h(
        'div',
        { class: 'login-columns' },
        h('div', { class: 'login-col' }, h('h2', null, 'Mit Quick Connect'), qcBox),
        h(
          'div',
          { class: 'login-col' },
          h('h2', null, 'Mit Passwort'),
          usersRow,
          h('div', { class: 'login-form', 'data-nav': 'column', 'data-nav-edge': 'leave' }, user, pass, button('Anmelden', doLogin, { primary: true })),
          status,
        ),
      ),
      h('div', { class: 'login-footer' }, button('Anderen Server wählen', () => serverStep(), { icon: 'arrow-back' })),
    );
    app.focus.setRoot(el, user);

    // Öffentliche Benutzer zum Antippen (wenn der Server sie zeigt)
    api
      .get<User[]>('/Users/Public')
      .then((users) => {
        for (const u of users.slice(0, 8)) {
          const img = api.userImageUrl(u, 120);
          usersRow.appendChild(
            h(
              'div',
              {
                class: 'public-user focusable',
                onclick: () => {
                  user.value = u.Name;
                  app.focus.focus(pass);
                },
              },
              img ? h('img', { src: img, alt: '' }) : h('div', { class: 'avatar' }, u.Name.slice(0, 1).toUpperCase()),
              h('span', null, u.Name),
            ),
          );
        }
      })
      .catch(() => undefined);

    startQuickConnect(api, qcBox, server, serverName);
  }

  async function startQuickConnect(api: Jellyfin, box: HTMLElement, server: string, serverName: string): Promise<void> {
    stopQuickConnect();
    const gen = qcGeneration;
    try {
      if (!(await api.quickConnectEnabled())) {
        clear(box);
        box.appendChild(h('p', { class: 'login-hint' }, 'Quick Connect ist auf diesem Server ausgeschaltet. Du kannst es im Jellyfin-Dashboard unter „Allgemein“ einschalten.'));
        return;
      }
      const qc = await api.quickConnectInitiate();
      if (gen !== qcGeneration) return;
      clear(box);
      box.append(
        h('div', { class: 'qc-code' }, qc.Code),
        h(
          'ol',
          { class: 'qc-steps' },
          h('li', null, 'Am Handy oder PC Jellyfin öffnen (App oder Website).'),
          h('li', null, 'Oben rechts auf dein Profilbild, dann „Quick Connect“.'),
          h('li', null, 'Diesen Code eingeben und bestätigen.'),
        ),
        h('p', { class: 'login-hint' }, 'Der Fernseher meldet sich danach von selbst an.'),
      );
      const poll = async () => {
        if (gen !== qcGeneration) return;
        try {
          const st = await api.quickConnectStatus(qc.Secret);
          if (gen !== qcGeneration) return;
          if (st.Authenticated) {
            const r = await api.authenticateQuickConnect(qc.Secret);
            stopQuickConnect();
            onLoggedIn(server, serverName, r.AccessToken, r.User);
            return;
          }
        } catch (e) {
          // Code abgelaufen: neuen holen
          if (e instanceof ApiError && (e.status === 404 || e.status === 401)) {
            startQuickConnect(api, box, server, serverName);
            return;
          }
        }
        qcTimer = window.setTimeout(poll, 3000);
      };
      qcTimer = window.setTimeout(poll, 3000);
    } catch {
      clear(box);
      box.appendChild(h('p', { class: 'login-hint' }, 'Quick Connect ist gerade nicht verfügbar.'));
    }
  }

  return {
    el,
    show() {
      if (!body.firstChild) searchStep();
    },
    destroy() {
      searchGeneration++;
      stopQuickConnect();
    },
    onKey(a) {
      // Zurück im Anmeldeschritt führt zur Serveradresse
      if (a === 'back' && body.querySelector('.login-columns')) {
        serverStep();
        return true;
      }
      return false;
    },
  };
}
