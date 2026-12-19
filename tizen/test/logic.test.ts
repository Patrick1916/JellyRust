import { test } from 'node:test';
import assert from 'node:assert/strict';
import { actionFor } from '../src/keys.ts';
import { pickNext, type Box } from '../src/focus.ts';
import { clock, endsAt, episodeCode, runtime } from '../src/format.ts';
import { normalizeServerUrl, queryString } from '../src/api.ts';
import { activeCues, cleanCueText, toCues } from '../src/player/subtitles.ts';
import { trickplayFrame, pickTrickplay } from '../src/player/trickplay.ts';
import { deviceProfile } from '../src/player/profile.ts';

const box = (left: number, top: number, w = 100, h = 100): Box => ({ left, top, right: left + w, bottom: top + h });

test('Fernbedienungstasten', () => {
  assert.equal(actionFor({ keyCode: 10009 }), 'back');
  assert.equal(actionFor({ keyCode: 10252 }), 'playpause');
  assert.equal(actionFor({ keyCode: 427 }), 'next');
  assert.equal(actionFor({ keyCode: 37, key: 'ArrowLeft' }), 'left');
  assert.equal(actionFor({ keyCode: 8, key: 'Backspace' }), 'back');
  assert.equal(actionFor({ keyCode: 8, key: 'Backspace' }, true), null);
  assert.equal(actionFor({ keyCode: 65, key: 'a' }), null);
});

test('räumliche Navigation: direkt darunter schlägt schräg darunter', () => {
  const from = box(100, 0);
  const cands = [box(400, 150), box(110, 300), box(90, 150)];
  assert.equal(pickNext(from, cands, 'down'), 2);
});

test('räumliche Navigation: nur in Pfeilrichtung', () => {
  const from = box(500, 500);
  const cands = [box(300, 500), box(700, 500), box(500, 300)];
  assert.equal(pickNext(from, cands, 'right'), 1);
  assert.equal(pickNext(from, cands, 'left'), 0);
  assert.equal(pickNext(from, cands, 'up'), 2);
  assert.equal(pickNext(from, cands, 'down'), -1);
});

test('räumliche Navigation: von der Leiste in die Reihe unter dem Reiter', () => {
  const tab = box(800, 20, 150, 60);
  const cards = [box(96, 600, 220, 330), box(348, 600, 220, 330), box(852, 600, 220, 330)];
  assert.equal(pickNext(tab, cards, 'down'), 2);
});

test('Zeitangaben', () => {
  assert.equal(clock(65), '1:05');
  assert.equal(clock(3725), '1:02:05');
  assert.equal(runtime(5_400 * 1e7), '1 Std. 30 Min.');
  assert.equal(runtime(2_880 * 1e7), '48 Min.');
  assert.equal(runtime(10 * 1e7), '< 1 Min.');
  assert.equal(episodeCode(1, 3), 'S1:F3');
  assert.equal(endsAt(3600, new Date(2026, 0, 1, 20, 15)), 'Endet um 21:15');
});

test('Serveradresse', () => {
  assert.equal(normalizeServerUrl('192.168.1.5:8096'), 'http://192.168.1.5:8096');
  assert.equal(normalizeServerUrl('https://jf.example.org/jellyfin/'), 'https://jf.example.org/jellyfin');
  assert.equal(normalizeServerUrl('http://nas:8096/web/index.html'), 'http://nas:8096');
  assert.throws(() => normalizeServerUrl('  '));
  assert.equal(queryString({ a: 1, b: undefined, c: 'x y', d: true }), '?a=1&c=x%20y&d=true');
});

test('Untertitel', () => {
  assert.equal(cleanCueText('{\\an8}Hallo\\NWelt'), 'Hallo\nWelt');
  assert.equal(cleanCueText('<i>leise</i><br/>laut'), 'leise\nlaut');
  const cues = toCues([
    { StartPositionTicks: 10e7, EndPositionTicks: 12e7, Text: 'zwei' },
    { StartPositionTicks: 1e7, EndPositionTicks: 3e7, Text: 'eins' },
    { StartPositionTicks: 11e7, EndPositionTicks: 13e7, Text: 'drei' },
  ]);
  assert.deepEqual(activeCues(cues, 2).map((c) => c.text), ['eins']);
  assert.deepEqual(activeCues(cues, 11.5).map((c) => c.text), ['zwei', 'drei']);
  assert.deepEqual(activeCues(cues, 5), []);
  assert.deepEqual(activeCues(cues, 0), []);
});

test('Trickplay-Kacheln', () => {
  const info = { Width: 320, Height: 180, TileWidth: 10, TileHeight: 10, ThumbnailCount: 250, Interval: 10000 };
  assert.deepEqual(trickplayFrame(info, 0), { tile: 0, x: 0, y: 0 });
  assert.deepEqual(trickplayFrame(info, 125), { tile: 0, x: 2 * 320, y: 180 });
  assert.deepEqual(trickplayFrame(info, 1005), { tile: 1, x: 0, y: 0 });
  assert.deepEqual(trickplayFrame(info, 99999), { tile: 2, x: 9 * 320, y: 4 * 180 });
  const item = { Id: 'x', Name: 'x', Type: 'Movie', Trickplay: { src: { '320': info, '640': { ...info, Width: 640 } } } };
  assert.equal(pickTrickplay(item, 'src', 400)?.width, 320);
  assert.equal(pickTrickplay(item, 'anders', 600)?.width, 640);
  assert.equal(pickTrickplay({ Id: 'y', Name: 'y', Type: 'Movie' }, 'src'), null);
});

test('Geräteprofil: Fernseher spielt MKV/HEVC direkt, Bildschirm-Untertitel werden eingebrannt', () => {
  const p = deviceProfile({ maxBitrate: 0, tv: true }) as {
    DirectPlayProfiles: { Container: string; VideoCodec: string; AudioCodec: string }[];
    SubtitleProfiles: { Format: string; Method: string }[];
    MaxStreamingBitrate: number;
  };
  assert.match(p.DirectPlayProfiles[0].Container, /mkv/);
  assert.match(p.DirectPlayProfiles[0].VideoCodec, /hevc/);
  assert.doesNotMatch(p.DirectPlayProfiles[0].AudioCodec, /dts|truehd/);
  assert.equal(p.SubtitleProfiles.find((s) => s.Format === 'pgssub')?.Method, 'Encode');
  assert.equal(p.SubtitleProfiles.find((s) => s.Format === 'srt')?.Method, 'External');
  assert.equal((deviceProfile({ maxBitrate: 4_000_000, tv: true }) as { MaxStreamingBitrate: number }).MaxStreamingBitrate, 4_000_000);
});

test('Eingebaute Server: Reihenfolge, Doppelte, erste Antwort gewinnt', async () => {
  const { candidateServers, firstReachable, KNOWN_SERVERS } = await import('../src/servers.ts');
  assert.ok(KNOWN_SERVERS.indexOf('https://jellyfin.home.arpa') >= 0);
  assert.ok(KNOWN_SERVERS.indexOf('http://192.168.178.120:8096') >= 0);
  for (const u of KNOWN_SERVERS) assert.equal(normalizeServerUrl(u), u);
  assert.deepEqual(
    candidateServers('https://jellyfin.home.arpa/web/', ['https://jellyfin.home.arpa/', '10.0.0.5:8096', ''], normalizeServerUrl),
    ['https://jellyfin.home.arpa', 'http://10.0.0.5:8096'],
  );
  assert.deepEqual(candidateServers('', ['http://a'], normalizeServerUrl), ['http://a']);
  const later = (ms: number, ok: boolean) => new Promise<string>((res, rej) => setTimeout(() => (ok ? res('x') : rej(new Error())), ms));
  const delays: Record<string, [number, boolean]> = { a: [5, false], b: [30, true], c: [10, true] };
  assert.deepEqual(await firstReachable(['a', 'b', 'c'], (u) => later(...delays[u])), { url: 'c', info: 'x' });
  assert.equal(await firstReachable(['a'], (u) => later(...delays[u])), null);
  assert.equal(await firstReachable([], () => later(1, true)), null);
});
