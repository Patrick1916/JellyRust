// Tasten der Samsung-Fernbedienung (und der Tastatur beim Testen im Browser)
// auf Aktionen der App abbilden.

export type Action =
  | 'up'
  | 'down'
  | 'left'
  | 'right'
  | 'enter'
  | 'back'
  | 'play'
  | 'pause'
  | 'playpause'
  | 'stop'
  | 'ff'
  | 'rw'
  | 'next'
  | 'prev'
  | 'red'
  | 'green'
  | 'yellow'
  | 'blue'
  | 'info'
  | 'imeDone'
  | 'imeCancel';

/** Tasten, die eine Tizen-App ausdrücklich anmelden muss, um sie zu bekommen. */
export const TIZEN_KEYS = [
  'MediaPlayPause',
  'MediaPlay',
  'MediaPause',
  'MediaStop',
  'MediaFastForward',
  'MediaRewind',
  'MediaTrackPrevious',
  'MediaTrackNext',
  'ColorF0Red',
  'ColorF1Green',
  'ColorF2Yellow',
  'ColorF3Blue',
  'ChannelUp',
  'ChannelDown',
  'Info',
];

const BY_CODE: Record<number, Action> = {
  37: 'left',
  38: 'up',
  39: 'right',
  40: 'down',
  13: 'enter',
  10009: 'back', // Zurück-Taste der Fernbedienung
  27: 'back', // Esc beim Testen am PC
  10252: 'playpause',
  415: 'play',
  19: 'pause',
  413: 'stop',
  417: 'ff',
  412: 'rw',
  10233: 'next',
  10232: 'prev',
  427: 'next', // Programm hoch
  428: 'prev', // Programm runter
  403: 'red',
  404: 'green',
  405: 'yellow',
  406: 'blue',
  457: 'info',
  65376: 'imeDone', // „Fertig“ der Bildschirmtastatur
  65385: 'imeCancel', // „Abbrechen“ der Bildschirmtastatur
};

const BY_KEY: Record<string, Action> = {
  ArrowLeft: 'left',
  ArrowUp: 'up',
  ArrowRight: 'right',
  ArrowDown: 'down',
  Enter: 'enter',
  Escape: 'back',
  XF86Back: 'back',
  GoBack: 'back',
  MediaPlayPause: 'playpause',
  MediaPlay: 'play',
  MediaPause: 'pause',
  MediaStop: 'stop',
  MediaFastForward: 'ff',
  MediaRewind: 'rw',
  MediaTrackNext: 'next',
  MediaTrackPrevious: 'prev',
};

/**
 * Aktion zu einem Tastendruck. `inText` ist wahr, solange ein Textfeld den
 * Fokus hat: dann gehören Rücktaste und Leertaste dem Feld.
 */
export function actionFor(e: { keyCode: number; key?: string }, inText = false): Action | null {
  const byCode = BY_CODE[e.keyCode];
  if (byCode) return byCode;
  if (e.key) {
    const byKey = BY_KEY[e.key];
    if (byKey) return byKey;
    if (!inText) {
      if (e.key === 'Backspace') return 'back';
      if (e.key === ' ') return 'playpause';
    }
  }
  return null;
}

export function isArrow(a: Action): a is 'up' | 'down' | 'left' | 'right' {
  return a === 'up' || a === 'down' || a === 'left' || a === 'right';
}
