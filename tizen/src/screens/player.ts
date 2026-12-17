// Player mit Bedienung über die Fernbedienung.
//
// Ohne eingeblendete Leiste:  OK = Pause/Weiter, Links/Rechts = spulen
// (gedrückt halten spult schneller, mit Vorschaubild), Hoch/Runter = Leiste
// zeigen, Zurück = beenden. Medientasten (Play, Pause, Stop, Vor/Zurück,
// Programm hoch/runter für die nächste/vorige Folge) gehen immer.

import type { Item, MediaSegment, MediaSource, MediaStream, PlaybackReport } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { button, clear, h, icon } from '../dom.ts';
import { clock, endsAt, episodeCode, joinMeta, runtime, secondsToTicks, ticksToSeconds, timeOfDay } from '../format.ts';
import type { Action } from '../keys.ts';
import { isTizen } from '../platform.ts';
import { createBackend, type Backend } from '../player/backend.ts';
import { deviceProfile } from '../player/profile.ts';
import { activeCues, toCues, type Cue } from '../player/subtitles.ts';
import { pickTrickplay, trickplayFrame, type TrickplayChoice } from '../player/trickplay.ts';
import { card, cardImage } from '../ui/cards.ts';
import { menu } from '../ui/dialog.ts';

export interface PlayOptions {
  /** Startpunkt; ohne Angabe ab der gespeicherten Stelle. */
  startSeconds?: number;
  audioIndex?: number;
  subtitleIndex?: number;
}

const SKIP_LABELS: Record<string, string> = {
  Intro: 'Intro überspringen',
  Recap: 'Rückblick überspringen',
  Preview: 'Vorschau überspringen',
  Commercial: 'Werbung überspringen',
};

const OSD_TIMEOUT = 5000;
const NEXT_COUNTDOWN = 10;

export function playerScreen(startItem: Item, startOpts: PlayOptions = {}): Screen {
  // ---- Oberfläche ----
  const videoHost = h('div', { class: 'video-host' });
  const subsEl = h('div', { class: 'subs' });
  const spinner = h('div', { class: 'player-spinner hidden' }, h('div', { class: 'spinner' }));
  const titleEl = h('div', { class: 'osd-title' });
  const subtitleEl = h('div', { class: 'osd-subtitle' });
  const clockEl = h('div', { class: 'osd-clock' });
  const posEl = h('span', { class: 'osd-pos' });
  const remainEl = h('span', { class: 'osd-remain' });
  const fill = h('div', { class: 'bar-fill' });
  const buffered = h('div', { class: 'bar-pending' });
  const knob = h('div', { class: 'bar-knob' });
  const chapterMarks = h('div', { class: 'bar-marks' });
  const thumb = h('div', { class: 'seek-thumb hidden' }, h('div', { class: 'seek-thumb-img' }), h('div', { class: 'seek-thumb-time' }));
  const bar = h(
    'div',
    { class: 'seekbar focusable', 'data-nav-down': '.osd-buttons' },
    h('div', { class: 'bar-track' }, buffered, fill, chapterMarks),
    knob,
    thumb,
  );
  const playBtn = button('', togglePause, { icon: 'pause', cls: 'round big' });
  playBtn.dataset.autofocus = 'true';
  const nextBtn = button('Nächste Folge', () => playNext(), { icon: 'skip-next', cls: 'hidden' });
  const autoplayBtn = button('', toggleAutoplay, { icon: 'playlist' });
  const episodesBtn = button('Folgen', () => openEpisodes(), { icon: 'tv', cls: 'hidden' });
  // Folgenauswahl unten in der Leiste: alle Folgen der Serie, aktuelle vorgewählt
  const epTitle = h('div', { class: 'osd-episodes-title' });
  const epRow = h('div', { class: 'row-cards hscroll', 'data-nav': 'row', 'data-pad': '96' });
  const epStrip = h('div', { class: 'osd-episodes hidden' }, epTitle, epRow);
  const buttons = h(
    'div',
    { class: 'osd-buttons', 'data-nav': 'row' },
    button('', () => seekBy(-10, true), { icon: 'replay', cls: 'round' }),
    playBtn,
    button('', () => seekBy(30, true), { icon: 'forward', cls: 'round' }),
    nextBtn,
    episodesBtn,
    button('Ton', chooseAudio, { icon: 'audio' }),
    button('Untertitel', chooseSubtitles, { icon: 'subtitles' }),
    autoplayBtn,
  );
  const osd = h(
    'div',
    { class: 'osd hidden' },
    h('div', { class: 'osd-top' }, h('div', null, titleEl, subtitleEl), clockEl),
    h('div', { class: 'osd-bottom' }, bar, h('div', { class: 'osd-times' }, posEl, remainEl), buttons, epStrip),
  );
  const skipBtn = button('', skipSegment, { icon: 'skip-next', cls: 'skip-btn hidden', primary: true });
  const nextImg = h('div', { class: 'nextup-img' });
  const nextTitle = h('div', { class: 'nextup-title' });
  const nextCount = h('div', { class: 'nextup-count' });
  const nextPlay = button('Jetzt abspielen', () => playNext(), { icon: 'play', primary: true });
  const nextUp = h(
    'div',
    { class: 'nextup hidden' },
    nextImg,
    h('div', { class: 'nextup-body' }, h('div', { class: 'nextup-label' }, 'Nächste Folge'), nextTitle, nextCount, h('div', { 'data-nav': 'row' }, nextPlay)),
  );
  const pauseBadge = h('div', { class: 'pause-badge hidden' }, icon('pause'));
  const el = h('div', { class: 'player' }, videoHost, subsEl, spinner, pauseBadge, osd, skipBtn, nextUp);

  // ---- Zustand ----
  let item = startItem;
  let source: MediaSource | null = null;
  let playSessionId: string | undefined;
  let method: PlaybackReport['PlayMethod'] = 'DirectPlay';
  let audioIndex: number | undefined;
  let subtitleIndex = -1;
  let cues: Cue[] = [];
  let segments: MediaSegment[] = [];
  let trick: TrickplayChoice | null = null;
  let next: Item | null = null;
  let prev: Item | null = null;
  let duration = 0;
  let started = false;
  let closing = false;
  let loadToken = 0;
  let osdTimer = 0;
  let tickTimer = 0;
  let reportTimer = 0;
  let pendingSeek: number | null = null;
  let seekTimer = 0;
  let seekPresses = 0;
  let lastSeekPress = 0;
  let nextDismissed = false;
  let countdown = -1;
  let countdownTimer = 0;
  let skippedSegments = new Set<MediaSegment>();

  const backend: Backend = createBackend(videoHost, {
    onEnded: () => onEnded(),
    onError: (msg) => {
      if (!started) return;
      app.toast(msg, 6000);
      exit();
    },
    onBuffering: (b) => spinner.classList.toggle('hidden', !b),
  });

  // ---- Laden und Abspielen ----

  async function start(it: Item, opts: PlayOptions, forceTranscode = false): Promise<void> {
    const token = ++loadToken;
    item = it;
    started = false;
    spinner.classList.remove('hidden');
    hideNextUp();
    nextDismissed = false;
    skippedSegments = new Set();
    cues = [];
    renderSubs([]);
    updateTitles();

    const startSeconds = opts.startSeconds ?? ticksToSeconds(it.UserData?.PlaybackPositionTicks);
    try {
      const info = await app.api.playbackInfo(it.Id, {
        DeviceProfile: deviceProfile({ maxBitrate: app.prefs.maxBitrate, tv: isTizen, av1: tizenVersion() >= 6 }),
        MaxStreamingBitrate: app.prefs.maxBitrate || undefined,
        AudioStreamIndex: opts.audioIndex,
        SubtitleStreamIndex: opts.subtitleIndex,
        EnableDirectPlay: !forceTranscode,
        EnableDirectStream: !forceTranscode,
      });
      if (token !== loadToken) return;
      if (info.ErrorCode) throw new Error(errorText(info.ErrorCode));
      source = info.MediaSources[0];
      if (!source) throw new Error('Keine Medienquelle gefunden.');
      playSessionId = info.PlaySessionId;
      audioIndex = opts.audioIndex ?? source.DefaultAudioStreamIndex;
      subtitleIndex = opts.subtitleIndex ?? source.DefaultSubtitleStreamIndex ?? -1;
      const stream = app.api.streamUrl(it.Id, source, playSessionId);
      method = stream.method;
      duration = ticksToSeconds(source.RunTimeTicks || it.RunTimeTicks);
      await backend.load(stream.url, startSeconds);
      if (token !== loadToken || closing) return;
      started = true;
      spinner.classList.add('hidden');
      applyAudio();
      loadSubtitles();
      report('start');
      loadExtras(it, source.Id);
      showOsd();
    } catch (e) {
      if (token !== loadToken) return;
      app.toast((e as Error).message, 6000);
      exit();
    }
  }

  function errorText(code: string): string {
    switch (code) {
      case 'NotAllowed':
        return 'Dieser Titel darf mit deinem Konto nicht abgespielt werden.';
      case 'NoCompatibleStream':
        return 'Der Server findet kein passendes Format für diesen Fernseher.';
      case 'RateLimitExceeded':
        return 'Die Bitrate-Grenze des Servers ist erreicht.';
      default:
        return 'Abspielen nicht möglich (' + code + ').';
    }
  }

  /** Kapitel, Trickplay, Segmente und Folgen davor/danach nachladen. */
  function loadExtras(it: Item, sourceId: string): void {
    const token = loadToken;
    segments = [];
    trick = null;
    next = null;
    prev = null;
    clear(chapterMarks);
    nextBtn.classList.add('hidden');
    episodesBtn.classList.add('hidden');
    closeEpisodes();
    clear(epRow);
    app.api
      .mediaSegments(it.Id)
      .then((r) => {
        if (token === loadToken) segments = r.Items || [];
      })
      .catch(() => undefined);
    app.api
      .playbackItem(it.Id)
      .then((full) => {
        if (token !== loadToken) return;
        trick = pickTrickplay(full, sourceId);
        const chapters = (full as Item & { Chapters?: { StartPositionTicks: number }[] }).Chapters || [];
        if (duration > 0) {
          for (const c of chapters) {
            const pct = (ticksToSeconds(c.StartPositionTicks) / duration) * 100;
            if (pct > 0.5 && pct < 99.5) chapterMarks.appendChild(h('div', { class: 'bar-mark', style: { left: pct + '%' } }));
          }
        }
      })
      .catch(() => undefined);
    if (it.Type === 'Episode' && it.SeriesId) {
      app.api
        .episodes(it.SeriesId)
        .then((r) => {
          if (token !== loadToken) return;
          const i = r.Items.findIndex((e) => e.Id === it.Id);
          if (i < 0) return;
          next = r.Items[i + 1] || null;
          prev = i > 0 ? r.Items[i - 1] : null;
          nextBtn.classList.toggle('hidden', !next);
          buildEpisodes(r.Items, it);
        })
        .catch(() => undefined);
    }
  }

  // ---- Folgenauswahl ----

  function buildEpisodes(eps: Item[], current: Item): void {
    clear(epRow);
    if (eps.length < 2) return;
    let currentCard: HTMLElement | null = null;
    for (const ep of eps) {
      const c = card(ep, 'thumb', (picked) => {
        if (picked.Id === item.Id) {
          closeEpisodes();
          app.focus.focus(playBtn, false);
          return;
        }
        report('stopped');
        start(picked, { startSeconds: ticksToSeconds(picked.UserData?.PlaybackPositionTicks) }).catch(() => undefined);
      });
      c.querySelector('.card-title')!.textContent = joinMeta([episodeCode(ep.ParentIndexNumber, ep.IndexNumber), ep.Name]);
      const sub = c.querySelector('.card-sub');
      if (sub) sub.textContent = ep.Id === current.Id ? 'Läuft gerade' : runtime(ep.RunTimeTicks);
      if (ep.Id === current.Id) {
        c.classList.add('current');
        currentCard = c;
      }
      epRow.appendChild(c);
    }
    (epRow as HTMLElement & { _jrLast?: HTMLElement })._jrLast = currentCard || undefined;
    epTitle.textContent = 'Folgen  ·  ' + (current.SeriesName || '');
    episodesBtn.classList.remove('hidden');
  }

  function episodesOpen(): boolean {
    return !epStrip.classList.contains('hidden');
  }

  function openEpisodes(): void {
    if (!epRow.firstChild) return;
    epStrip.classList.remove('hidden');
    osd.classList.add('episodes-open');
    const cur = epRow.querySelector<HTMLElement>('.card.current') || epRow.querySelector<HTMLElement>('.card');
    if (cur) {
      epRow.scrollLeft = Math.max(0, cur.offsetLeft - 96);
      app.focus.focus(cur, false);
    }
  }

  function closeEpisodes(): void {
    epStrip.classList.add('hidden');
    osd.classList.remove('episodes-open');
  }

  function updateTitles(): void {
    if (item.Type === 'Episode') {
      titleEl.textContent = item.SeriesName || item.Name;
      subtitleEl.textContent = joinMeta([episodeCode(item.ParentIndexNumber, item.IndexNumber), item.Name]);
    } else {
      titleEl.textContent = item.Name;
      subtitleEl.textContent = item.ProductionYear ? String(item.ProductionYear) : '';
    }
    updateAutoplayBtn();
  }

  function updateAutoplayBtn(): void {
    const label = autoplayBtn.querySelector('.label') || autoplayBtn.appendChild(h('span', { class: 'label' }));
    autoplayBtn.classList.remove('icon-only');
    label.textContent = app.autoplay ? 'Autoplay: an' : 'Autoplay: aus';
    autoplayBtn.classList.toggle('on', app.autoplay);
  }

  async function toggleAutoplay(): Promise<void> {
    await app.setAutoplay(!app.autoplay);
    updateAutoplayBtn();
    app.toast(app.autoplay ? 'Nächste Folge startet automatisch.' : 'Nächste Folge startet nicht mehr automatisch.');
  }

  // ---- Ton und Untertitel ----

  function streams(type: string): MediaStream[] {
    return (source?.MediaStreams || []).filter((s) => s.Type === type);
  }

  function applyAudio(): void {
    if (audioIndex === undefined || method === 'Transcode') return;
    const audio = streams('Audio').filter((s) => !s.IsExternal);
    const ordinal = audio.findIndex((s) => s.Index === audioIndex);
    if (ordinal > 0) backend.selectAudio(ordinal);
  }

  function chooseAudio(): void {
    const audio = streams('Audio');
    if (!audio.length) {
      app.toast('Keine Tonspuren gefunden.');
      return;
    }
    menu(
      'Tonspur',
      audio.map((s) => ({
        label: s.DisplayTitle || s.Language || 'Spur ' + s.Index,
        checked: s.Index === audioIndex,
        action: () => {
          if (s.Index === audioIndex) return;
          const internal = audio.filter((a) => !a.IsExternal);
          const ordinal = internal.findIndex((a) => a.Index === s.Index);
          if (method !== 'Transcode' && ordinal >= 0 && backend.selectAudio(ordinal)) {
            audioIndex = s.Index;
            report('progress', 'AudioTrackChange');
            return;
          }
          // Geht nicht direkt: Server liefert den Ton passend neu
          restartAt({ audioIndex: s.Index, subtitleIndex }, true);
        },
      })),
      () => showOsd(),
    );
  }

  function chooseSubtitles(): void {
    const subs = streams('Subtitle');
    const options = [
      {
        label: 'Aus',
        checked: subtitleIndex < 0,
        action: () => setSubtitle(-1),
      },
      ...subs.map((s) => ({
        label: s.DisplayTitle || s.Language || 'Spur ' + s.Index,
        sub: s.IsTextSubtitleStream ? undefined : 'wird ins Bild eingerechnet',
        checked: s.Index === subtitleIndex,
        action: () => setSubtitle(s.Index),
      })),
    ];
    menu('Untertitel', options, () => showOsd());
  }

  function burnedIn(): boolean {
    const s = streams('Subtitle').find((x) => x.Index === subtitleIndex);
    return !!s && !s.IsTextSubtitleStream;
  }

  function setSubtitle(index: number): void {
    if (index === subtitleIndex) return;
    const target = streams('Subtitle').find((s) => s.Index === index);
    const needsBurnIn = !!target && !target.IsTextSubtitleStream;
    if (needsBurnIn || burnedIn()) {
      restartAt({ audioIndex, subtitleIndex: index }, needsBurnIn);
      return;
    }
    subtitleIndex = index;
    loadSubtitles();
    report('progress', 'SubtitleTrackChange');
  }

  function loadSubtitles(): void {
    cues = [];
    renderSubs([]);
    if (subtitleIndex < 0 || !source || burnedIn()) return;
    const token = loadToken;
    const idx = subtitleIndex;
    app.api
      .subtitleEvents(item.Id, source.Id, idx)
      .then((r) => {
        if (token === loadToken && idx === subtitleIndex) cues = toCues(r.TrackEvents || []);
      })
      .catch(() => app.toast('Untertitel konnten nicht geladen werden.'));
  }

  let shownCueKey = '';
  function renderSubs(list: Cue[]): void {
    const key = list.map((c) => c.start + c.text).join('|');
    if (key === shownCueKey) return;
    shownCueKey = key;
    clear(subsEl);
    for (const c of list) subsEl.appendChild(h('div', { class: 'cue' }, h('span', null, c.text)));
  }

  function restartAt(opts: PlayOptions, forceTranscode: boolean): void {
    const pos = currentTime();
    report('stopped');
    start(item, { ...opts, startSeconds: pos }, forceTranscode).catch(() => undefined);
  }

  // ---- Zeit, Spulen, Pause ----

  function currentTime(): number {
    return started ? backend.time() : 0;
  }

  function totalTime(): number {
    return duration || backend.duration();
  }

  function togglePause(): void {
    if (!started) return;
    if (backend.paused) {
      backend.play();
      report('progress', 'Unpause');
    } else {
      backend.pause();
      report('progress', 'Pause');
    }
    updatePlayState();
    showOsd();
  }

  function updatePlayState(): void {
    const paused = backend.paused;
    const ic = playBtn.querySelector('.icon');
    if (ic) ic.replaceWith(icon(paused ? 'play' : 'pause'));
    pauseBadge.classList.toggle('hidden', !paused || !osd.classList.contains('hidden'));
  }

  /** Spulen sammeln: mehrere Tastendrücke ergeben einen Sprung. */
  function seekBy(delta: number, immediate = false): void {
    if (!started) return;
    const base = pendingSeek ?? currentTime();
    const total = totalTime();
    pendingSeek = Math.max(0, total ? Math.min(total - 2, base + delta) : base + delta);
    updateProgress();
    clearTimeout(seekTimer);
    seekTimer = window.setTimeout(commitSeek, immediate ? 0 : 700);
  }

  function seekStep(dir: 1 | -1): void {
    const now = Date.now();
    seekPresses = now - lastSeekPress < 600 ? seekPresses + 1 : 0;
    lastSeekPress = now;
    const step = seekPresses < 6 ? 10 : seekPresses < 16 ? 30 : 60;
    seekBy(dir * step);
  }

  function commitSeek(): void {
    if (pendingSeek === null) return;
    const target = pendingSeek;
    pendingSeek = null;
    backend.seek(target);
    thumb.classList.add('hidden');
    hideNextUpIfEarly(target);
    report('progress', 'TimeUpdate');
  }

  function updateProgress(): void {
    const total = totalTime();
    const t = pendingSeek ?? currentTime();
    const pct = total ? Math.min(100, (t / total) * 100) : 0;
    fill.style.width = (pendingSeek !== null ? (currentTime() / total) * 100 : pct) + '%';
    buffered.style.width = pendingSeek !== null ? pct + '%' : '0';
    knob.style.left = pct + '%';
    posEl.textContent = clock(t);
    remainEl.textContent = total ? `-${clock(total - t)}  ·  ${endsAt(total - t)}` : '';
    clockEl.textContent = timeOfDay(new Date());
    if (pendingSeek !== null) showThumb(t, pct);
  }

  function showThumb(t: number, pct: number): void {
    thumb.classList.remove('hidden');
    thumb.style.left = pct + '%';
    (thumb.lastChild as HTMLElement).textContent = clock(t);
    const img = thumb.firstChild as HTMLElement;
    if (!trick || !source) {
      img.classList.add('hidden');
      return;
    }
    img.classList.remove('hidden');
    const f = trickplayFrame(trick.info, t);
    img.style.width = trick.info.Width + 'px';
    img.style.height = trick.info.Height + 'px';
    img.style.backgroundImage = `url("${app.api.trickplayTileUrl(item.Id, trick.width, f.tile, source.Id)}")`;
    img.style.backgroundPosition = `-${f.x}px -${f.y}px`;
  }

  // ---- Leiste ein/aus ----

  function osdVisible(): boolean {
    return !osd.classList.contains('hidden');
  }

  function showOsd(focus?: HTMLElement): void {
    const wasHidden = !osdVisible();
    osd.classList.remove('hidden');
    el.classList.add('osd-on');
    pauseBadge.classList.add('hidden');
    updateProgress();
    if (wasHidden && !app.topLayer()) app.focus.focus(focus || playBtn, false);
    else if (focus && !app.topLayer()) app.focus.focus(focus, false);
    armOsdTimer();
  }

  function armOsdTimer(): void {
    clearTimeout(osdTimer);
    osdTimer = window.setTimeout(() => {
      if (backend.paused || app.topLayer() || pendingSeek !== null || episodesOpen()) {
        armOsdTimer();
        return;
      }
      hideOsd();
    }, OSD_TIMEOUT);
  }

  function hideOsd(): void {
    closeEpisodes();
    osd.classList.add('hidden');
    el.classList.remove('osd-on');
    thumb.classList.add('hidden');
    updatePlayState();
    focusOverlay();
  }

  /** Ohne Leiste liegt der Fokus auf „Intro überspringen“ bzw. „Nächste Folge“. */
  function focusOverlay(evenWithOsd = false): void {
    if (app.topLayer() || app.top() !== screen) return;
    if (osdVisible() && !evenWithOsd) return;
    if (!nextUp.classList.contains('hidden')) app.focus.focus(nextPlay, false);
    else if (!skipBtn.classList.contains('hidden')) app.focus.focus(skipBtn, false);
    else app.focus.clear();
  }

  // ---- Segmente (Intro usw.) und nächste Folge ----

  let activeSegment: MediaSegment | null = null;
  let lastSkip: { seg: MediaSegment | null; at: number } = { seg: null, at: 0 };

  function checkSegments(t: number): void {
    // Direkt nach dem Überspringen hinkt die Zeit dem Sprung kurz hinterher:
    // den Knopf dann nicht gleich wieder zeigen.
    const justSkipped = (s: MediaSegment) => s === lastSkip.seg && Date.now() - lastSkip.at < 5000;
    const seg = segments.find(
      (s) => SKIP_LABELS[s.Type] && !justSkipped(s) && t >= ticksToSeconds(s.StartTicks) && t < ticksToSeconds(s.EndTicks) - 1,
    );
    if (seg && app.prefs.autoSkipIntro && seg.Type === 'Intro' && !skippedSegments.has(seg)) {
      skippedSegments.add(seg);
      lastSkip = { seg, at: Date.now() };
      backend.seek(ticksToSeconds(seg.EndTicks));
      app.toast('Intro übersprungen');
      return;
    }
    if (seg !== activeSegment) {
      activeSegment = seg || null;
      if (seg) {
        skipBtn.querySelector('.label')?.remove();
        skipBtn.appendChild(h('span', { class: 'label' }, SKIP_LABELS[seg.Type]));
        skipBtn.classList.remove('hidden', 'icon-only');
        // Ohne Leiste oder solange niemand etwas anderes gewählt hat: Fokus auf den Knopf
        if (!osdVisible() || app.focus.current === playBtn || !app.focus.current) focusOverlay(true);
      } else {
        skipBtn.classList.add('hidden');
        if (!osdVisible()) focusOverlay();
        else if (app.focus.current === skipBtn) app.focus.focus(playBtn, false);
      }
    }
    // Abspann: nächste Folge anbieten
    if (next && !nextDismissed && nextUp.classList.contains('hidden')) {
      const outro = segments.find((s) => s.Type === 'Outro');
      const total = totalTime();
      const outroStart = outro ? ticksToSeconds(outro.StartTicks) : total ? total - 30 : Infinity;
      if (t >= outroStart && t < total - 0.5) showNextUp();
    }
  }

  function skipSegment(): void {
    if (!activeSegment) return;
    backend.seek(ticksToSeconds(activeSegment.EndTicks));
    skippedSegments.add(activeSegment);
    lastSkip = { seg: activeSegment, at: Date.now() };
    skipBtn.classList.add('hidden');
    activeSegment = null;
    if (osdVisible()) app.focus.focus(playBtn, false);
    else focusOverlay();
    report('progress', 'TimeUpdate');
  }

  function showNextUp(): void {
    if (!next) return;
    clear(nextImg);
    const url = cardImage(next, 'thumb');
    nextImg.style.backgroundImage = url ? `url("${url}")` : 'none';
    nextTitle.textContent = joinMeta([episodeCode(next.ParentIndexNumber, next.IndexNumber), next.Name]);
    nextUp.classList.remove('hidden');
    if (app.autoplay) {
      countdown = NEXT_COUNTDOWN;
      tickCountdown();
    } else {
      countdown = -1;
      nextCount.textContent = 'Zurück blendet aus';
    }
    // Die Leiste weicht, damit OK direkt die nächste Folge startet
    if (osdVisible() && pendingSeek === null && !app.topLayer()) hideOsd();
    else if (!osdVisible()) focusOverlay();
  }

  function tickCountdown(): void {
    clearTimeout(countdownTimer);
    if (countdown < 0 || nextUp.classList.contains('hidden')) return;
    nextCount.textContent = `Startet in ${countdown} s  ·  Zurück bricht ab`;
    if (countdown === 0) {
      playNext();
      return;
    }
    countdown--;
    countdownTimer = window.setTimeout(tickCountdown, 1000);
  }

  function hideNextUp(): void {
    clearTimeout(countdownTimer);
    countdown = -1;
    nextUp.classList.add('hidden');
  }

  function hideNextUpIfEarly(t: number): void {
    const outro = segments.find((s) => s.Type === 'Outro');
    const total = totalTime();
    const outroStart = outro ? ticksToSeconds(outro.StartTicks) : total - 30;
    if (t < outroStart) {
      hideNextUp();
      nextDismissed = false;
    }
  }

  function playNext(): void {
    if (!next) return;
    const n = next;
    report('stopped');
    start(n, { startSeconds: 0 }).catch(() => undefined);
  }

  function playPrevious(): void {
    if (currentTime() > 15 || !prev) {
      backend.seek(0);
      report('progress', 'TimeUpdate');
      return;
    }
    const p = prev;
    report('stopped');
    start(p, { startSeconds: 0 }).catch(() => undefined);
  }

  function onEnded(): void {
    if (closing) return;
    if (next && app.autoplay && !nextDismissed) {
      playNext();
      return;
    }
    exit();
  }

  // ---- Fortschritt an den Server ----

  function reportBody(): PlaybackReport {
    return {
      ItemId: item.Id,
      MediaSourceId: source?.Id || item.Id,
      PlaySessionId: playSessionId,
      PositionTicks: secondsToTicks(currentTime()),
      IsPaused: backend.paused,
      PlayMethod: method,
      AudioStreamIndex: audioIndex,
      SubtitleStreamIndex: subtitleIndex >= 0 ? subtitleIndex : undefined,
      CanSeek: true,
    };
  }

  function report(kind: 'start' | 'progress' | 'stopped', eventName?: string): void {
    if (!source) return;
    const body = reportBody();
    const api = app.api;
    if (kind === 'start') api.reportStart(body).catch(() => undefined);
    else if (kind === 'progress') api.reportProgress({ ...body, EventName: eventName || 'TimeUpdate' }).catch(() => undefined);
    else {
      api.reportStopped(body).catch(() => undefined);
      if (method === 'Transcode' && playSessionId) api.stopEncoding(playSessionId).catch(() => undefined);
    }
  }

  // ---- Schleife ----

  function tick(): void {
    if (!started) return;
    const t = currentTime();
    if (osdVisible()) updateProgress();
    renderSubs(cues.length ? activeCues(cues, t) : []);
    checkSegments(t);
  }

  function exit(): void {
    if (closing) return;
    closing = true;
    if (started) report('stopped');
    app.pop();
  }

  function onVisibility(): void {
    if (document.hidden && started && !backend.paused) {
      backend.pause();
      report('progress', 'Pause');
      updatePlayState();
      showOsd();
    }
  }

  // ---- Tasten ----

  function onKey(a: Action, e: KeyboardEvent): boolean {
    const visible = osdVisible();
    if (visible) armOsdTimer();
    switch (a) {
      case 'back':
        if (!nextUp.classList.contains('hidden')) {
          nextDismissed = true;
          hideNextUp();
          if (visible) app.focus.focus(playBtn, false);
          else focusOverlay();
          return true;
        }
        if (visible && episodesOpen()) {
          closeEpisodes();
          app.focus.focus(episodesBtn, false);
          return true;
        }
        if (visible) {
          hideOsd();
          return true;
        }
        exit();
        return true;
      case 'stop':
        exit();
        return true;
      case 'playpause':
        togglePause();
        return true;
      case 'play':
        if (backend.paused) togglePause();
        return true;
      case 'pause':
        if (!backend.paused) togglePause();
        return true;
      case 'ff':
        seekStep(1);
        showOsd(bar);
        return true;
      case 'rw':
        seekStep(-1);
        showOsd(bar);
        return true;
      case 'next':
        if (next) playNext();
        return true;
      case 'prev':
        playPrevious();
        return true;
      case 'info':
        if (visible) hideOsd();
        else showOsd();
        return true;
    }
    if (!visible) {
      if (a === 'left' || a === 'right') {
        seekStep(a === 'right' ? 1 : -1);
        showOsd(bar);
        return true;
      }
      if (a === 'enter') {
        // Eingeblendete Angebote haben Vorrang, egal wo der Fokus gerade ist
        if (!nextUp.classList.contains('hidden')) playNext();
        else if (!skipBtn.classList.contains('hidden')) skipSegment();
        else togglePause();
        return true;
      }
      if (a === 'up' || a === 'down') {
        showOsd();
        return true;
      }
      return true;
    }
    if (app.focus.current === bar) {
      if (a === 'left' || a === 'right') {
        seekStep(a === 'right' ? 1 : -1);
        return true;
      }
      if (a === 'enter') {
        if (pendingSeek !== null) {
          clearTimeout(seekTimer);
          commitSeek();
        } else togglePause();
        return true;
      }
      if (a === 'up') {
        // Von der Zeitleiste nach oben zu „Intro überspringen“ bzw. „Nächste Folge“
        if (!nextUp.classList.contains('hidden')) app.focus.focus(nextPlay);
        else if (!skipBtn.classList.contains('hidden')) app.focus.focus(skipBtn);
        return true;
      }
    }
    if (a === 'down' && (app.focus.current === skipBtn || app.focus.current === nextPlay) && visible) {
      app.focus.focus(bar);
      return true;
    }
    if (a === 'down' && buttons.contains(app.focus.current) && epRow.firstChild) {
      openEpisodes();
      return true;
    }
    if (a === 'up' && episodesOpen() && epStrip.contains(app.focus.current)) {
      closeEpisodes();
      app.focus.focus(episodesBtn, false);
      return true;
    }
    if (a === 'up' && buttons.contains(app.focus.current)) {
      app.focus.focus(bar);
      return true;
    }
    void e;
    return false;
  }

  const screen: Screen = {
    el,
    transparent: isTizen,
    show() {
      if (!tickTimer) {
        tickTimer = window.setInterval(tick, 250);
        reportTimer = window.setInterval(() => started && report('progress'), 10000);
        document.addEventListener('visibilitychange', onVisibility);
        start(startItem, startOpts).catch(() => undefined);
      }
      focusOverlay();
    },
    destroy() {
      closing = true;
      loadToken++;
      clearInterval(tickTimer);
      clearInterval(reportTimer);
      clearTimeout(osdTimer);
      clearTimeout(seekTimer);
      clearTimeout(countdownTimer);
      document.removeEventListener('visibilitychange', onVisibility);
      backend.destroy();
    },
    onKey,
  };
  return screen;
}

function tizenVersion(): number {
  const m = /Tizen\s+(\d+(?:\.\d+)?)/.exec(navigator.userAgent);
  return m ? parseFloat(m[1]) : 0;
}
