// Untertitel als Text über dem Bild. Die Ereignisse liefert der Server
// (auch für eingebettete Spuren), gezeichnet wird hier.

export interface Cue {
  start: number;
  end: number;
  text: string;
}

/** ASS-Steuerzeichen und HTML entfernen, Zeilenumbrüche erhalten. */
export function cleanCueText(raw: string): string {
  return raw
    .replace(/\{[^}]*\}/g, '')
    .replace(/\\N/gi, '\n')
    .replace(/<br\s*\/?>/gi, '\n')
    .replace(/<[^>]+>/g, '')
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&nbsp;/g, ' ')
    .trim();
}

export function toCues(events: { StartPositionTicks: number; EndPositionTicks: number; Text: string }[]): Cue[] {
  return events
    .map((e) => ({ start: e.StartPositionTicks / 1e7, end: e.EndPositionTicks / 1e7, text: cleanCueText(e.Text) }))
    .filter((c) => c.text)
    .sort((a, b) => a.start - b.start);
}

/** Alle Untertitel, die zur Zeit `t` (Sekunden) zu sehen sind. */
export function activeCues(cues: Cue[], t: number): Cue[] {
  // binäre Suche nach dem letzten Start <= t
  let lo = 0;
  let hi = cues.length - 1;
  let idx = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (cues[mid].start <= t) {
      idx = mid;
      lo = mid + 1;
    } else hi = mid - 1;
  }
  const out: Cue[] = [];
  // Überlappende Einträge davor mitnehmen (selten mehr als ein paar)
  for (let i = idx; i >= 0 && i > idx - 8; i--) {
    if (cues[i].end > t) out.unshift(cues[i]);
  }
  return out;
}
