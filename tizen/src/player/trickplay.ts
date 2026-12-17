// Vorschaubilder beim Spulen (Jellyfin-Trickplay: Kacheln mit vielen Bildern).

import type { Item, TrickplayInfo } from '../api.ts';

export interface TrickplayChoice {
  width: number;
  info: TrickplayInfo;
}

/** Auflösung nahe `preferred` wählen. */
export function pickTrickplay(item: Item, sourceId: string, preferred = 320): TrickplayChoice | null {
  const bySource = item.Trickplay?.[sourceId] || (item.Trickplay ? Object.values(item.Trickplay)[0] : undefined);
  if (!bySource) return null;
  let best: TrickplayChoice | null = null;
  for (const key of Object.keys(bySource)) {
    const info = bySource[key];
    const width = Number(key) || info.Width;
    if (!best || Math.abs(width - preferred) < Math.abs(best.width - preferred)) best = { width, info };
  }
  return best;
}

/** Kachel-Nummer und Ausschnitt für die Zeit `seconds`. */
export function trickplayFrame(info: TrickplayInfo, seconds: number): { tile: number; x: number; y: number } {
  const perTile = info.TileWidth * info.TileHeight;
  const n = Math.min(Math.max(0, Math.floor((seconds * 1000) / info.Interval)), Math.max(0, info.ThumbnailCount - 1));
  const inTile = n % perTile;
  return {
    tile: Math.floor(n / perTile),
    x: (inTile % info.TileWidth) * info.Width,
    y: Math.floor(inTile / info.TileWidth) * info.Height,
  };
}
