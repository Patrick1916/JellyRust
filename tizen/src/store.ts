// Dauerhaft gespeicherte Einstellungen (localStorage überlebt Neustarts des Fernsehers).

export interface Account {
  server: string;
  serverName: string;
  userId: string;
  userName: string;
  token: string;
}

export interface Prefs {
  /** Intro ohne Nachfrage überspringen. */
  autoSkipIntro: boolean;
  /** Höchste Bitrate in Bit/s, 0 = automatisch. */
  maxBitrate: number;
}

const DEFAULT_PREFS: Prefs = { autoSkipIntro: false, maxBitrate: 0 };

function read<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

function write(key: string, value: unknown): void {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Speicher voll oder gesperrt: dann eben nur für diese Sitzung
  }
}

export function deviceId(): string {
  let id = read<string>('jr.deviceId');
  if (!id) {
    id = 'jellyrust-tizen-' + Math.random().toString(36).slice(2) + Date.now().toString(36);
    write('jr.deviceId', id);
  }
  return id;
}

export function loadAccount(): Account | null {
  return read<Account>('jr.account');
}

export function saveAccount(a: Account | null): void {
  write('jr.account', a);
}

export function lastServer(): string {
  return read<string>('jr.lastServer') || '';
}

export function saveLastServer(url: string): void {
  write('jr.lastServer', url);
}

export function loadPrefs(): Prefs {
  return { ...DEFAULT_PREFS, ...(read<Partial<Prefs>>('jr.prefs') || {}) };
}

export function savePrefs(p: Prefs): void {
  write('jr.prefs', p);
}
