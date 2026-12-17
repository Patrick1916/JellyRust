// Alles, was nur auf dem Fernseher (Tizen) anders ist als im Browser.

import { TIZEN_KEYS } from './keys.ts';

interface TizenGlobal {
  tvinputdevice?: { registerKeyBatch?(keys: string[]): void; registerKey?(key: string): void };
  application?: { getCurrentApplication(): { exit(): void } };
}

declare global {
  interface Window {
    tizen?: TizenGlobal;
    webapis?: {
      avplay?: AvPlay;
      productinfo?: { getDuid?(): string; getRealModel?(): string; getModel?(): string };
    };
  }
}

/** Die Teile der Samsung-AVPlay-Schnittstelle, die JellyRust nutzt. */
export interface AvPlay {
  open(url: string): void;
  close(): void;
  prepareAsync(ok: () => void, err: (e: unknown) => void): void;
  play(): void;
  pause(): void;
  stop(): void;
  seekTo(ms: number, ok?: () => void, err?: (e: unknown) => void): void;
  jumpForward?(ms: number, ok?: () => void, err?: (e: unknown) => void): void;
  jumpBackward?(ms: number, ok?: () => void, err?: (e: unknown) => void): void;
  getCurrentTime(): number;
  getDuration(): number;
  getState(): string;
  setDisplayRect(x: number, y: number, w: number, h: number): void;
  setDisplayMethod?(method: string): void;
  setListener(l: Record<string, (...args: never[]) => void>): void;
  getTotalTrackInfo(): { index: number; type: string; extra_info: string }[];
  setSelectTrack(type: string, index: number): void;
  setSilentSubtitle?(silent: boolean): void;
  setStreamingProperty?(prop: string, value: string): void;
}

export const isTizen = typeof window !== 'undefined' && !!window.tizen;

export function avplay(): AvPlay | null {
  return (typeof window !== 'undefined' && window.webapis?.avplay) || null;
}

/** Medien- und Farbtasten anmelden; ohne das kommen sie nie an. */
export function registerKeys(): void {
  const input = window.tizen?.tvinputdevice;
  if (!input) return;
  try {
    if (input.registerKeyBatch) {
      input.registerKeyBatch(TIZEN_KEYS);
      return;
    }
  } catch {
    // einzeln versuchen
  }
  for (const k of TIZEN_KEYS) {
    try {
      input.registerKey?.(k);
    } catch {
      // Taste gibt es auf diesem Modell nicht
    }
  }
}

export function exitApp(): void {
  try {
    window.tizen?.application?.getCurrentApplication().exit();
  } catch {
    // im Browser gibt es nichts zu beenden
  }
}

/** Gerätename für den Server (erscheint im Jellyfin-Dashboard). */
export function deviceName(): string {
  try {
    const model = window.webapis?.productinfo?.getRealModel?.() || window.webapis?.productinfo?.getModel?.();
    if (model) return `Samsung ${model}`;
  } catch {
    // egal
  }
  return isTizen ? 'Samsung Smart TV' : 'Browser';
}
