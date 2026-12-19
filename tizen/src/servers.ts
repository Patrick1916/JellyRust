// Fest eingebaute Server-Adressen. Die App fragt beim Start alle gleichzeitig an
// und nimmt den ersten, der antwortet, damit nach einer Neuinstallation niemand
// die Adresse mit der Fernbedienung tippen muss. Weitere Adresse einfach als
// neue Zeile ergänzen (z. B. für den zweiten Fernseher in einem anderen Netz).

export const KNOWN_SERVERS: string[] = [
  'https://jellyfin.home.arpa',
  'http://192.168.178.120:8096',
];

/** Wie lange eine Adresse antworten darf, bevor sie als nicht erreichbar gilt. */
export const PROBE_TIMEOUT_MS = 5000;

/**
 * Liste für die Suche: zuletzt benutzte Adresse zuerst, dann die eingebauten,
 * ohne Doppelte. Für Tests kann window.__JELLYRUST_SERVERS__ die eingebauten ersetzen.
 */
export function candidateServers(last: string, known: string[] = builtIn(), normalize: (s: string) => string = (s) => s): string[] {
  const out: string[] = [];
  for (const raw of [last, ...known]) {
    if (!raw) continue;
    let url: string;
    try {
      url = normalize(raw);
    } catch {
      continue;
    }
    if (out.indexOf(url) < 0) out.push(url);
  }
  return out;
}

function builtIn(): string[] {
  const override = typeof window !== 'undefined' ? (window as { __JELLYRUST_SERVERS__?: unknown }).__JELLYRUST_SERVERS__ : undefined;
  return Array.isArray(override) ? override.map(String) : KNOWN_SERVERS;
}

/**
 * Fragt alle Adressen gleichzeitig an und liefert die erste, die antwortet,
 * oder null, wenn keine antwortet. (Promise.any gibt es auf älteren Fernsehern nicht.)
 */
export function firstReachable<T>(urls: string[], probe: (url: string) => Promise<T>): Promise<{ url: string; info: T } | null> {
  return new Promise((resolve) => {
    if (!urls.length) {
      resolve(null);
      return;
    }
    let pending = urls.length;
    let done = false;
    for (const url of urls) {
      probe(url).then(
        (info) => {
          if (done) return;
          done = true;
          resolve({ url, info });
        },
        () => {
          if (--pending === 0 && !done) {
            done = true;
            resolve(null);
          }
        },
      );
    }
  });
}
