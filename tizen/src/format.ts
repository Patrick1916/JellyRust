// Zeiten und Metadaten für die Anzeige (deutsch).

export const TICKS_PER_SECOND = 10_000_000;

export function ticksToSeconds(ticks: number | undefined | null): number {
  return ticks ? ticks / TICKS_PER_SECOND : 0;
}

export function secondsToTicks(s: number): number {
  return Math.round(s * TICKS_PER_SECOND);
}

/** 3725 -> "1:02:05", 65 -> "1:05". */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const mm = h > 0 ? String(m).padStart(2, '0') : String(m);
  return `${h > 0 ? h + ':' : ''}${mm}:${String(sec).padStart(2, '0')}`;
}

/** Laufzeit wie "1 Std. 42 Min." oder "48 Min.". */
export function runtime(ticks: number | undefined | null): string {
  const secs = ticksToSeconds(ticks);
  if (!secs) return '';
  if (secs < 60) return '< 1 Min.';
  const min = Math.round(secs / 60);
  const h = Math.floor(min / 60);
  const m = min % 60;
  if (h === 0) return `${m} Min.`;
  return m ? `${h} Std. ${m} Min.` : `${h} Std.`;
}

/** Uhrzeit "21:43". */
export function timeOfDay(d: Date): string {
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

/** "Endet um 21:43", gerechnet ab jetzt mit der verbleibenden Zeit. */
export function endsAt(remainingSeconds: number, now = new Date()): string {
  return 'Endet um ' + timeOfDay(new Date(now.getTime() + remainingSeconds * 1000));
}

/** "S1:F3" für Folgen. */
export function episodeCode(season?: number | null, episode?: number | null): string {
  if (season == null && episode == null) return '';
  const parts: string[] = [];
  if (season != null) parts.push(`S${season}`);
  if (episode != null) parts.push(`F${episode}`);
  return parts.join(':');
}

export function joinMeta(parts: (string | number | null | undefined | false)[]): string {
  return parts.filter((p) => p !== null && p !== undefined && p !== false && p !== '').join('  ·  ');
}
