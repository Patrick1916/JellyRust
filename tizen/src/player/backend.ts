// Abspiel-Motor: auf dem Fernseher Samsungs AVPlay (spielt MKV, HEVC, AC3
// usw. selbst), im Browser ein <video>-Element zum Entwickeln und Testen.

import { avplay, type AvPlay } from '../platform.ts';

export interface BackendEvents {
  onEnded(): void;
  onError(msg: string): void;
  onBuffering(buffering: boolean): void;
}

export interface Backend {
  load(url: string, startSeconds: number): Promise<void>;
  play(): void;
  pause(): void;
  readonly paused: boolean;
  seek(seconds: number): void;
  time(): number;
  duration(): number;
  /** n-te Tonspur der Datei wählen; false, wenn das hier nicht geht. */
  selectAudio(ordinal: number): boolean;
  destroy(): void;
}

export function createBackend(host: HTMLElement, ev: BackendEvents): Backend {
  const av = avplay();
  return av ? new AvPlayBackend(av, host, ev) : new Html5Backend(host, ev);
}

class AvPlayBackend implements Backend {
  private av: AvPlay;
  private ev: BackendEvents;
  private obj: HTMLElement;
  private isPaused = false;
  private opened = false;

  constructor(av: AvPlay, host: HTMLElement, ev: BackendEvents) {
    this.av = av;
    this.ev = ev;
    // AVPlay zeichnet hinter die Seite; dieses Objekt reserviert die Fläche.
    this.obj = document.createElement('object');
    this.obj.setAttribute('type', 'application/avplayer');
    this.obj.className = 'av-object';
    host.appendChild(this.obj);
  }

  load(url: string, startSeconds: number): Promise<void> {
    const av = this.av;
    this.close();
    av.open(url);
    this.opened = true;
    av.setDisplayRect(0, 0, 1920, 1080);
    try {
      av.setDisplayMethod?.('PLAYER_DISPLAY_MODE_LETTER_BOX');
    } catch {
      // ältere Modelle
    }
    av.setListener({
      onbufferingstart: () => this.ev.onBuffering(true),
      onbufferingcomplete: () => this.ev.onBuffering(false),
      onstreamcompleted: () => this.ev.onEnded(),
      onerror: (e: never) => this.ev.onError('Wiedergabefehler: ' + String(e)),
      onsubtitlechange: () => undefined,
    });
    return new Promise((resolve, reject) => {
      av.prepareAsync(
        () => {
          try {
            av.setSilentSubtitle?.(true);
          } catch {
            // egal
          }
          const go = () => {
            av.play();
            this.isPaused = false;
            resolve();
          };
          if (startSeconds > 1) av.seekTo(Math.floor(startSeconds * 1000), go, go);
          else go();
        },
        (e) => reject(new Error('Video lässt sich nicht öffnen (' + String(e) + ').')),
      );
    });
  }

  play(): void {
    this.av.play();
    this.isPaused = false;
  }

  pause(): void {
    this.av.pause();
    this.isPaused = true;
  }

  get paused(): boolean {
    return this.isPaused;
  }

  seek(seconds: number): void {
    const target = Math.max(0, Math.floor(seconds * 1000));
    const fallback = () => {
      // Manche Modelle lehnen seekTo in bestimmten Zuständen ab; relativ springen geht dann meist.
      try {
        const delta = target - this.av.getCurrentTime();
        if (delta > 0) this.av.jumpForward?.(delta);
        else if (delta < 0) this.av.jumpBackward?.(-delta);
      } catch {
        // nichts mehr zu machen
      }
    };
    try {
      this.av.seekTo(target, () => undefined, fallback);
    } catch {
      fallback();
    }
  }

  time(): number {
    try {
      return this.av.getCurrentTime() / 1000;
    } catch {
      return 0;
    }
  }

  duration(): number {
    try {
      return this.av.getDuration() / 1000;
    } catch {
      return 0;
    }
  }

  selectAudio(ordinal: number): boolean {
    try {
      const tracks = this.av.getTotalTrackInfo().filter((t) => t.type === 'AUDIO');
      const t = tracks[ordinal];
      if (!t) return false;
      this.av.setSelectTrack('AUDIO', t.index);
      return true;
    } catch {
      return false;
    }
  }

  private close(): void {
    if (!this.opened) return;
    try {
      this.av.stop();
    } catch {
      // schon gestoppt
    }
    try {
      this.av.close();
    } catch {
      // schon zu
    }
    this.opened = false;
  }

  destroy(): void {
    this.close();
    this.obj.remove();
  }
}

class Html5Backend implements Backend {
  private video: HTMLVideoElement;
  private ev: BackendEvents;

  constructor(host: HTMLElement, ev: BackendEvents) {
    this.ev = ev;
    this.video = document.createElement('video');
    this.video.className = 'html5-video';
    this.video.setAttribute('playsinline', '');
    host.appendChild(this.video);
    this.video.addEventListener('ended', () => this.ev.onEnded());
    this.video.addEventListener('waiting', () => this.ev.onBuffering(true));
    this.video.addEventListener('playing', () => this.ev.onBuffering(false));
    this.video.addEventListener('error', () => {
      const err = this.video.error;
      if (err) this.ev.onError(`Wiedergabefehler (${err.code}).`);
    });
  }

  load(url: string, startSeconds: number): Promise<void> {
    const v = this.video;
    return new Promise((resolve, reject) => {
      const onMeta = () => {
        cleanup();
        if (startSeconds > 1) v.currentTime = startSeconds;
        v.play().then(resolve, (e: Error) => {
          // Autoplay-Sperre im Browser: trotzdem als geladen melden
          if (e && e.name === 'NotAllowedError') resolve();
          else reject(e);
        });
      };
      const onErr = () => {
        cleanup();
        reject(new Error('Video lässt sich im Browser nicht abspielen.'));
      };
      const cleanup = () => {
        v.removeEventListener('loadedmetadata', onMeta);
        v.removeEventListener('error', onErr);
      };
      v.addEventListener('loadedmetadata', onMeta);
      v.addEventListener('error', onErr);
      v.src = url;
      v.load();
    });
  }

  play(): void {
    this.video.play().catch(() => undefined);
  }

  pause(): void {
    this.video.pause();
  }

  get paused(): boolean {
    return this.video.paused;
  }

  seek(seconds: number): void {
    this.video.currentTime = Math.max(0, seconds);
  }

  time(): number {
    return this.video.currentTime || 0;
  }

  duration(): number {
    return isFinite(this.video.duration) ? this.video.duration : 0;
  }

  selectAudio(): boolean {
    return false;
  }

  destroy(): void {
    this.video.pause();
    this.video.removeAttribute('src');
    this.video.load();
    this.video.remove();
  }
}
