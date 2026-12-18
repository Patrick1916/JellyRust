// Schlanker Jellyfin-12-Client für den Fernseher. Entspricht in den genutzten
// Endpunkten crates/jf-api der Desktop-App.

import { deviceId } from './store.ts';
import { deviceName } from './platform.ts';

export const APP_NAME = 'JellyRust TV';
declare const __APP_VERSION__: string;
export const APP_VERSION = typeof __APP_VERSION__ === 'string' ? __APP_VERSION__ : '0.0.0';

export interface UserData {
  PlaybackPositionTicks?: number;
  PlayedPercentage?: number;
  Played?: boolean;
  IsFavorite?: boolean;
  UnplayedItemCount?: number;
}

export interface MediaStream {
  Index: number;
  Type: 'Video' | 'Audio' | 'Subtitle' | string;
  Codec?: string;
  Language?: string;
  DisplayTitle?: string;
  Title?: string;
  IsDefault?: boolean;
  IsForced?: boolean;
  IsExternal?: boolean;
  IsTextSubtitleStream?: boolean;
  DeliveryMethod?: string;
  DeliveryUrl?: string;
  Channels?: number;
}

export interface MediaSource {
  Id: string;
  Container?: string;
  ETag?: string;
  SupportsDirectPlay?: boolean;
  SupportsDirectStream?: boolean;
  SupportsTranscoding?: boolean;
  TranscodingUrl?: string;
  MediaStreams?: MediaStream[];
  DefaultAudioStreamIndex?: number;
  DefaultSubtitleStreamIndex?: number;
  RunTimeTicks?: number;
}

export interface TrickplayInfo {
  Width: number;
  Height: number;
  TileWidth: number;
  TileHeight: number;
  ThumbnailCount: number;
  Interval: number;
}

export interface Person {
  Id: string;
  Name: string;
  Role?: string;
  Type?: string;
  PrimaryImageTag?: string;
}

export interface Item {
  Id: string;
  Name: string;
  Type: string;
  CollectionType?: string;
  Overview?: string;
  ProductionYear?: number;
  PremiereDate?: string;
  OfficialRating?: string;
  CommunityRating?: number;
  CriticRating?: number;
  RunTimeTicks?: number;
  Genres?: string[];
  Taglines?: string[];
  SeriesId?: string;
  SeriesName?: string;
  SeasonId?: string;
  SeasonName?: string;
  ParentIndexNumber?: number;
  IndexNumber?: number;
  ImageTags?: Record<string, string>;
  BackdropImageTags?: string[];
  ParentBackdropItemId?: string;
  ParentBackdropImageTags?: string[];
  ParentThumbItemId?: string;
  ParentThumbImageTag?: string;
  ParentLogoItemId?: string;
  ParentLogoImageTag?: string;
  SeriesPrimaryImageTag?: string;
  PrimaryImageAspectRatio?: number;
  UserData?: UserData;
  ChildCount?: number;
  People?: Person[];
  MediaSources?: MediaSource[];
  Trickplay?: Record<string, Record<string, TrickplayInfo>>;
  Status?: string;
  EndDate?: string;
}

export interface ItemsResult {
  Items: Item[];
  TotalRecordCount: number;
}

export interface PlaybackInfo {
  MediaSources: MediaSource[];
  PlaySessionId?: string;
  ErrorCode?: string;
}

export interface MediaSegment {
  Type: string;
  StartTicks: number;
  EndTicks: number;
}

export interface UserConfiguration {
  EnableNextEpisodeAutoPlay?: boolean;
  [key: string]: unknown;
}

export interface User {
  Id: string;
  Name: string;
  PrimaryImageTag?: string;
  Configuration?: UserConfiguration;
}

export interface PlaybackReport {
  ItemId: string;
  MediaSourceId: string;
  PlaySessionId?: string;
  PositionTicks: number;
  IsPaused: boolean;
  PlayMethod: 'DirectPlay' | 'DirectStream' | 'Transcode';
  AudioStreamIndex?: number;
  SubtitleStreamIndex?: number;
  CanSeek: boolean;
}

export class ApiError extends Error {
  readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

/** "jelly.local:8096" -> "http://jelly.local:8096", ohne Schrägstrich am Ende. */
export function normalizeServerUrl(input: string): string {
  let s = input.trim();
  if (!s) throw new Error('Bitte eine Serveradresse eingeben.');
  if (!/^https?:\/\//i.test(s)) s = 'http://' + s;
  const u = new URL(s);
  let path = u.pathname.replace(/\/+$/, '');
  // Wer die Adresse aus dem Browser kopiert, bringt oft /web/ mit.
  path = path.replace(/\/web(\/index\.html)?$/i, '');
  return `${u.protocol}//${u.host}${path}`;
}

export function authHeader(token?: string): string {
  const esc = (v: string) => v.replace(/"/g, "'");
  let h =
    `MediaBrowser Client="${esc(APP_NAME)}", Device="${esc(deviceName())}", ` +
    `DeviceId="${esc(deviceId())}", Version="${esc(APP_VERSION)}"`;
  if (token) h += `, Token="${esc(token)}"`;
  return h;
}

type Query = Record<string, string | number | boolean | undefined | null>;

export function queryString(q: Query): string {
  const parts: string[] = [];
  for (const k of Object.keys(q)) {
    const v = q[k];
    if (v === undefined || v === null || v === '') continue;
    parts.push(encodeURIComponent(k) + '=' + encodeURIComponent(String(v)));
  }
  return parts.length ? '?' + parts.join('&') : '';
}

const LIST_FIELDS = 'PrimaryImageAspectRatio,Overview,Genres';

export class Jellyfin {
  readonly server: string;
  token: string;
  userId: string;

  constructor(server: string, token = '', userId = '') {
    this.server = server;
    this.token = token;
    this.userId = userId;
  }

  url(path: string, q: Query = {}): string {
    return this.server + path + queryString(q);
  }

  async request<T>(method: string, path: string, q: Query = {}, body?: unknown, timeoutMs = 20000): Promise<T> {
    const ctrl = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const timer = ctrl ? setTimeout(() => ctrl.abort(), timeoutMs) : 0;
    let resp: Response;
    try {
      resp = await fetch(this.url(path, q), {
        method,
        headers: {
          Authorization: authHeader(this.token),
          Accept: 'application/json',
          ...(body !== undefined ? { 'Content-Type': 'application/json' } : {}),
        },
        body: body !== undefined ? JSON.stringify(body) : undefined,
        signal: ctrl?.signal,
      });
    } catch (e) {
      throw new ApiError(0, 'Server nicht erreichbar. Adresse und Netzwerk prüfen.');
    } finally {
      if (timer) clearTimeout(timer);
    }
    if (!resp.ok) {
      if (resp.status === 401) throw new ApiError(401, 'Anmeldung abgelaufen oder falsch.');
      throw new ApiError(resp.status, `Server meldet Fehler ${resp.status}.`);
    }
    if (resp.status === 204) return undefined as T;
    const text = await resp.text();
    return (text ? JSON.parse(text) : undefined) as T;
  }

  get<T>(path: string, q: Query = {}): Promise<T> {
    return this.request<T>('GET', path, q);
  }

  post<T>(path: string, body?: unknown, q: Query = {}): Promise<T> {
    return this.request<T>('POST', path, q, body ?? {});
  }

  // ---- Anmeldung ----

  publicInfo(timeoutMs = 8000): Promise<{ ServerName: string; Version: string; Id: string }> {
    return this.request('GET', '/System/Info/Public', {}, undefined, timeoutMs);
  }

  async authenticate(username: string, password: string): Promise<{ AccessToken: string; User: User }> {
    const r = await this.post<{ AccessToken: string; User: User }>('/Users/AuthenticateByName', {
      Username: username,
      Pw: password,
    });
    this.token = r.AccessToken;
    this.userId = r.User.Id;
    return r;
  }

  quickConnectEnabled(): Promise<boolean> {
    return this.get<boolean>('/QuickConnect/Enabled');
  }

  quickConnectInitiate(): Promise<{ Code: string; Secret: string; Authenticated: boolean }> {
    return this.post('/QuickConnect/Initiate');
  }

  quickConnectStatus(secret: string): Promise<{ Authenticated: boolean }> {
    return this.get('/QuickConnect/Connect', { secret });
  }

  async authenticateQuickConnect(secret: string): Promise<{ AccessToken: string; User: User }> {
    const r = await this.post<{ AccessToken: string; User: User }>('/Users/AuthenticateWithQuickConnect', {
      Secret: secret,
    });
    this.token = r.AccessToken;
    this.userId = r.User.Id;
    return r;
  }

  logout(): Promise<void> {
    return this.post('/Sessions/Logout');
  }

  currentUser(): Promise<User> {
    return this.get('/Users/Me');
  }

  /** Benutzereinstellungen auf dem Server speichern (gelten für alle Geräte). */
  saveUserConfiguration(cfg: UserConfiguration): Promise<void> {
    return this.post('/Users/Configuration', cfg, { userId: this.userId });
  }

  // ---- Bibliothek ----

  views(): Promise<ItemsResult> {
    return this.get('/UserViews', { userId: this.userId });
  }

  items(q: Query): Promise<ItemsResult> {
    return this.get('/Items', {
      userId: this.userId,
      enableImageTypes: 'Primary,Backdrop,Thumb,Logo',
      imageTypeLimit: 1,
      fields: LIST_FIELDS,
      ...q,
    });
  }

  item(id: string): Promise<Item> {
    return this.get(`/Items/${id}`, { userId: this.userId });
  }

  resume(limit = 20): Promise<ItemsResult> {
    return this.get('/UserItems/Resume', {
      userId: this.userId,
      limit,
      mediaTypes: 'Video',
      fields: LIST_FIELDS,
      enableImageTypes: 'Primary,Backdrop,Thumb,Logo',
      imageTypeLimit: 1,
    });
  }

  nextUp(limit = 20, seriesId?: string): Promise<ItemsResult> {
    return this.get('/Shows/NextUp', {
      userId: this.userId,
      limit,
      seriesId,
      fields: LIST_FIELDS,
      enableImageTypes: 'Primary,Backdrop,Thumb,Logo',
      imageTypeLimit: 1,
      enableResumable: false,
    });
  }

  latest(parentId: string, limit = 24): Promise<Item[]> {
    return this.get('/Items/Latest', {
      userId: this.userId,
      parentId,
      limit,
      fields: LIST_FIELDS,
      enableImageTypes: 'Primary,Backdrop,Thumb,Logo',
      imageTypeLimit: 1,
    });
  }

  seasons(seriesId: string): Promise<ItemsResult> {
    return this.get(`/Shows/${seriesId}/Seasons`, { userId: this.userId, fields: 'ChildCount' });
  }

  episodes(seriesId: string, seasonId?: string): Promise<ItemsResult> {
    return this.get(`/Shows/${seriesId}/Episodes`, {
      userId: this.userId,
      seasonId,
      fields: 'Overview,PrimaryImageAspectRatio',
      enableImageTypes: 'Primary,Thumb',
      imageTypeLimit: 1,
    });
  }

  similar(id: string, limit = 16): Promise<ItemsResult> {
    return this.get(`/Items/${id}/Similar`, { userId: this.userId, limit, fields: LIST_FIELDS });
  }

  search(term: string, types: string, limit = 30): Promise<ItemsResult> {
    return this.items({ searchTerm: term, includeItemTypes: types, recursive: true, limit });
  }

  searchPeople(term: string, limit = 20): Promise<ItemsResult> {
    return this.get('/Persons', { userId: this.userId, searchTerm: term, limit, enableImageTypes: 'Primary' });
  }

  setFavorite(id: string, fav: boolean): Promise<UserData> {
    return this.request(fav ? 'POST' : 'DELETE', `/UserFavoriteItems/${id}`, { userId: this.userId });
  }

  setPlayed(id: string, played: boolean): Promise<UserData> {
    return this.request(played ? 'POST' : 'DELETE', `/UserPlayedItems/${id}`, { userId: this.userId });
  }

  // ---- Bilder (ohne Anmeldung abrufbar) ----

  imageUrl(id: string, type: string, tag: string | undefined, opts: { w?: number; h?: number } = {}): string {
    return this.url(`/Items/${id}/Images/${type}`, {
      tag,
      fillWidth: opts.w ? Math.round(opts.w) : undefined,
      fillHeight: opts.h ? Math.round(opts.h) : undefined,
      quality: 85,
    });
  }

  userImageUrl(user: User, h = 96): string | null {
    if (!user.PrimaryImageTag) return null;
    return this.url('/UserImage', { userId: user.Id, tag: user.PrimaryImageTag, fillHeight: h, quality: 90 });
  }

  // ---- Wiedergabe ----

  playbackInfo(
    id: string,
    body: {
      StartTimeTicks?: number;
      AudioStreamIndex?: number;
      SubtitleStreamIndex?: number;
      MaxStreamingBitrate?: number;
      MediaSourceId?: string;
      DeviceProfile: unknown;
      EnableDirectPlay?: boolean;
      EnableDirectStream?: boolean;
    },
  ): Promise<PlaybackInfo> {
    return this.post(
      `/Items/${id}/PlaybackInfo`,
      {
        UserId: this.userId,
        AutoOpenLiveStream: true,
        EnableDirectPlay: true,
        EnableDirectStream: true,
        EnableTranscoding: true,
        AllowVideoStreamCopy: true,
        AllowAudioStreamCopy: true,
        ...body,
      },
      { userId: this.userId },
    );
  }

  /** Ganzes Element mit Kapiteln und Trickplay-Daten. */
  playbackItem(id: string): Promise<Item> {
    return this.get(`/Items/${id}`, { userId: this.userId, fields: 'Trickplay,Chapters,MediaSources' });
  }

  mediaSegments(id: string): Promise<{ Items: MediaSegment[] }> {
    return this.get(`/MediaSegments/${id}`);
  }

  /** Untertitel als JSON-Ereignisse; das Bild zeichnet die App selbst. */
  subtitleEvents(
    itemId: string,
    sourceId: string,
    index: number,
  ): Promise<{ TrackEvents: { StartPositionTicks: number; EndPositionTicks: number; Text: string }[] }> {
    return this.get(`/Videos/${itemId}/${sourceId}/Subtitles/${index}/0/Stream.js`);
  }

  trickplayTileUrl(itemId: string, width: number, index: number, sourceId: string): string {
    return this.url(`/Videos/${itemId}/Trickplay/${width}/${index}.jpg`, {
      mediaSourceId: sourceId,
      ApiKey: this.token,
    });
  }

  /** Direkte Datei (Direct Play) oder die HLS-Adresse des Servers. */
  streamUrl(
    itemId: string,
    source: MediaSource,
    playSessionId?: string,
  ): { url: string; method: PlaybackReport['PlayMethod'] } {
    if (source.SupportsDirectPlay || source.SupportsDirectStream) {
      const ext = source.Container ? '.' + source.Container.split(',')[0] : '';
      const url = this.url(`/Videos/${itemId}/stream${ext}`, {
        static: true,
        mediaSourceId: source.Id,
        tag: source.ETag,
        playSessionId,
        deviceId: deviceId(),
        ApiKey: this.token,
      });
      return { url, method: source.SupportsDirectPlay ? 'DirectPlay' : 'DirectStream' };
    }
    if (source.TranscodingUrl) {
      let url = this.server + source.TranscodingUrl;
      if (!/[?&](api_key|ApiKey)=/i.test(url)) url += (url.includes('?') ? '&' : '?') + 'ApiKey=' + this.token;
      return { url, method: 'Transcode' };
    }
    throw new Error('Der Server bietet für diesen Titel keine abspielbare Quelle an.');
  }

  reportStart(r: PlaybackReport): Promise<void> {
    return this.post('/Sessions/Playing', r);
  }

  reportProgress(r: PlaybackReport & { EventName?: string }): Promise<void> {
    return this.post('/Sessions/Playing/Progress', r);
  }

  reportStopped(r: PlaybackReport): Promise<void> {
    return this.post('/Sessions/Playing/Stopped', r);
  }

  stopEncoding(playSessionId: string): Promise<void> {
    return this.request('DELETE', '/Videos/ActiveEncodings', { deviceId: deviceId(), playSessionId });
  }
}
