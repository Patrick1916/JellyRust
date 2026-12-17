// Detailseite für Filme, Serien und Folgen.
//
// Der erste Knopf (Abspielen bzw. Fortsetzen) hat sofort den Fokus: OK, OK
// startet also den Film. Bei Serien wechselt die Folgenreihe schon, wenn eine
// Staffel nur angewählt wird.

import type { Item, MediaStream } from '../api.ts';
import { app, type Screen } from '../app.ts';
import { button, clear, h } from '../dom.ts';
import { clock, endsAt, episodeCode, joinMeta, runtime, ticksToSeconds } from '../format.ts';
import { openItem, openPerson, playItem } from '../nav.ts';
import { card, personCard, row, type CardEl } from '../ui/cards.ts';
import { backdropLayer, metaLine } from '../ui/hero.ts';
import { backdropUrl, logoUrl } from '../ui/cards.ts';

export function detailScreen(initial: Item): Screen {
  const bg = backdropLayer();
  const content = h('div', { class: 'detail-content vscroll', 'data-pad': '160' });
  const el = h('div', { class: 'detail' }, bg.el, content);
  let item: Item = initial;
  let loaded = false;

  bg.set(backdropUrl(initial));

  async function load(): Promise<void> {
    item = await app.api.item(initial.Id);
    render();
    loaded = true;
  }

  function streamsLine(): string {
    const src = item.MediaSources?.[0];
    if (!src?.MediaStreams) return '';
    const audio = src.MediaStreams.filter((s) => s.Type === 'Audio');
    const subs = src.MediaStreams.filter((s) => s.Type === 'Subtitle');
    const video = src.MediaStreams.find((s) => s.Type === 'Video');
    const lang = (s: MediaStream) => s.Language?.toUpperCase() || s.DisplayTitle || '?';
    return joinMeta([
      video?.DisplayTitle,
      audio.length ? 'Ton: ' + uniq(audio.map(lang)).join(', ') : null,
      subs.length ? 'Untertitel: ' + uniq(subs.map(lang)).join(', ') : null,
    ]);
  }

  function render(): void {
    const keepFocus = app.focus.current;
    clear(content);
    bg.set(backdropUrl(item));
    const logo = logoUrl(item);
    const title = item.Type === 'Episode' ? item.SeriesName || item.Name : item.Name;
    const pos = ticksToSeconds(item.UserData?.PlaybackPositionTicks);
    const total = ticksToSeconds(item.RunTimeTicks);
    const header = h(
      'div',
      { class: 'detail-header' },
      logo ? h('img', { class: 'hero-logo', src: logo, alt: title }) : h('h1', null, title),
      item.Type === 'Episode'
        ? h('div', { class: 'detail-episode' }, joinMeta([episodeCode(item.ParentIndexNumber, item.IndexNumber), item.Name]))
        : null,
      h(
        'div',
        { class: 'hero-meta' },
        metaLine(item),
        total && item.Type !== 'Series' ? h('span', { class: 'ends' }, '  ·  ' + endsAt(total - pos)) : null,
      ),
      item.Genres?.length ? h('div', { class: 'detail-genres' }, item.Genres.slice(0, 4).join(' · ')) : null,
      item.Taglines?.[0] ? h('div', { class: 'detail-tagline' }, item.Taglines[0]) : null,
      h('div', { class: 'detail-overview' }, item.Overview || ''),
      h('div', { class: 'detail-streams' }, streamsLine()),
      actions(pos),
    );
    content.appendChild(header);

    if (item.Type === 'Series') content.appendChild(seriesSection());
    const people = (item.People || []).filter((p) => p.Type === 'Actor' || p.Type === 'Director').slice(0, 24);
    if (people.length) content.appendChild(row('Besetzung und Regie', people.map((p) => personCard(p, openPerson)), 'people'));
    if (item.Type === 'Movie' || item.Type === 'Series') {
      const similarHolder = h('div');
      content.appendChild(similarHolder);
      app.api
        .similar(item.Id, 16)
        .then((r) => {
          if (r.Items.length) similarHolder.appendChild(row('Ähnliche Titel', r.Items.map((i) => card(i, 'poster', openItem))));
        })
        .catch(() => undefined);
    }
    content.appendChild(h('div', { class: 'row-spacer small' }));

    if (keepFocus && keepFocus.isConnected) return;
    const again = keepFocus?.dataset.action && content.querySelector<HTMLElement>(`[data-action="${keepFocus.dataset.action}"]`);
    if (app.top() === screen && !app.topLayer()) app.focus.focus(again || app.focus.first() || content, false);
  }

  function actions(pos: number): HTMLElement {
    const ud = item.UserData || {};
    const btns: HTMLElement[] = [];
    if (item.Type === 'Series') {
      const b = button('Abspielen', () => playItem(item), { icon: 'play', primary: true, autofocus: true });
      b.dataset.action = 'play';
      btns.push(b);
      app.api
        .nextUp(1, item.Id)
        .then((r) => {
          const ep = r.Items[0];
          if (!ep) return;
          const label = b.querySelector('.label');
          const resume = ep.UserData?.PlaybackPositionTicks ? 'Fortsetzen' : 'Abspielen';
          if (label) label.textContent = `${resume}: ${episodeCode(ep.ParentIndexNumber, ep.IndexNumber)}`;
        })
        .catch(() => undefined);
    } else {
      if (pos > 0) {
        const r = button(`Fortsetzen ab ${clock(pos)}`, () => playItem(item, { startSeconds: pos }), {
          icon: 'play',
          primary: true,
          autofocus: true,
        });
        r.dataset.action = 'resume';
        btns.push(r);
        const s = button('Von vorn', () => playItem(item, { startSeconds: 0 }), { icon: 'restart' });
        s.dataset.action = 'restart';
        btns.push(s);
      } else {
        const p = button('Abspielen', () => playItem(item, { startSeconds: 0 }), { icon: 'play', primary: true, autofocus: true });
        p.dataset.action = 'play';
        btns.push(p);
      }
    }
    const played = button(ud.Played ? 'Gesehen' : 'Als gesehen markieren', togglePlayed, {
      icon: 'check',
      cls: ud.Played ? 'on' : '',
    });
    played.dataset.action = 'played';
    btns.push(played);
    const fav = button(ud.IsFavorite ? 'Favorit' : 'Zu Favoriten', toggleFavorite, {
      icon: ud.IsFavorite ? 'favorite' : 'favorite-border',
      cls: ud.IsFavorite ? 'on' : '',
    });
    fav.dataset.action = 'fav';
    btns.push(fav);
    if (item.Type === 'Episode' && item.SeriesId) {
      const s = button('Zur Serie', () => openItem({ Id: item.SeriesId!, Name: item.SeriesName || '', Type: 'Series' }), {
        icon: 'tv',
      });
      s.dataset.action = 'series';
      btns.push(s);
    }
    return h('div', { class: 'detail-actions', 'data-nav': 'row', 'data-scroll-top': 'true' }, btns);
  }

  async function togglePlayed(): Promise<void> {
    try {
      const ud = await app.api.setPlayed(item.Id, !item.UserData?.Played);
      item.UserData = { ...item.UserData, ...ud };
      render();
    } catch (e) {
      app.toast((e as Error).message);
    }
  }

  async function toggleFavorite(): Promise<void> {
    try {
      const ud = await app.api.setFavorite(item.Id, !item.UserData?.IsFavorite);
      item.UserData = { ...item.UserData, ...ud };
      render();
    } catch (e) {
      app.toast((e as Error).message);
    }
  }

  // ---- Serien: Staffeln und Folgen ----

  function seriesSection(): HTMLElement {
    const seasonRow = h('div', { class: 'season-tabs hscroll', 'data-nav': 'row' });
    const episodesRow = h('div', { class: 'row-cards hscroll', 'data-nav': 'row' });
    const epInfo = h('div', { class: 'episode-info' });
    const section = h(
      'section',
      { class: 'series-section' },
      h('div', { class: 'row', 'data-scroll-anchor': true }, h('h2', { class: 'row-title' }, 'Staffeln'), seasonRow),
      h('div', { class: 'row thumb', 'data-scroll-anchor': true }, h('h2', { class: 'row-title' }, 'Folgen'), episodesRow, epInfo),
    );
    let seasonTimer = 0;
    let shownSeason = '';
    let preferEpisode = '';

    episodesRow.addEventListener('jrfocus', (e) => {
      const ep = (e.target as CardEl)._item;
      if (!ep) return;
      epInfo.textContent = '';
      epInfo.append(
        h('div', { class: 'episode-info-title' }, joinMeta([episodeCode(ep.ParentIndexNumber, ep.IndexNumber), ep.Name, metaRuntime(ep)])),
        h('div', { class: 'episode-info-text' }, ep.Overview || 'Keine Beschreibung vorhanden.'),
      );
    });

    async function showSeason(seasonId: string): Promise<void> {
      if (shownSeason === seasonId) return;
      shownSeason = seasonId;
      const r = await app.api.episodes(item.Id, seasonId);
      if (shownSeason !== seasonId) return;
      clear(episodesRow);
      let target: HTMLElement | null = null;
      for (const ep of r.Items) {
        // OK auf einer Folge spielt sie ab (angefangene ab der letzten Stelle)
        const c = card(ep, 'thumb', (it) => playItem(it, { startSeconds: ticksToSeconds(it.UserData?.PlaybackPositionTicks) }));
        c.querySelector('.card-title')!.textContent = joinMeta([episodeCode(ep.ParentIndexNumber, ep.IndexNumber), ep.Name]);
        c.querySelector('.card-sub')?.remove();
        episodesRow.appendChild(c);
        if (ep.Id === preferEpisode) target = c;
      }
      if (!target) target = (episodesRow.querySelector('.card') as HTMLElement) || null;
      (episodesRow as HTMLElement & { _jrLast?: HTMLElement })._jrLast = target || undefined;
      if (target) {
        episodesRow.scrollLeft = Math.max(0, target.offsetLeft - 64);
        target.dispatchEvent(new CustomEvent('jrfocus', { bubbles: true }));
      }
    }

    Promise.all([app.api.seasons(item.Id), app.api.nextUp(1, item.Id).catch(() => ({ Items: [] as Item[] }))])
      .then(([seasons, next]) => {
        const nextEp = next.Items[0];
        preferEpisode = nextEp?.Id || '';
        let initial: HTMLElement | null = null;
        for (const s of seasons.Items) {
          const chip = h(
            'div',
            { class: 'chip focusable', onclick: () => showSeason(s.Id) },
            s.Name,
            s.UserData?.UnplayedItemCount ? h('span', { class: 'chip-count' }, String(s.UserData.UnplayedItemCount)) : null,
          );
          chip.addEventListener('jrfocus', () => {
            seasonRow.querySelectorAll('.chip.selected').forEach((c) => c.classList.remove('selected'));
            chip.classList.add('selected');
            clearTimeout(seasonTimer);
            seasonTimer = window.setTimeout(() => showSeason(s.Id).catch(() => undefined), 250);
          });
          seasonRow.appendChild(chip);
          if ((nextEp && nextEp.SeasonId === s.Id) || (!initial && !nextEp)) initial = chip;
        }
        initial = initial || (seasonRow.firstElementChild as HTMLElement);
        if (initial) {
          initial.classList.add('selected');
          (seasonRow as HTMLElement & { _jrLast?: HTMLElement })._jrLast = initial;
          const sid = seasons.Items[Array.prototype.indexOf.call(seasonRow.children, initial)]?.Id;
          if (sid) showSeason(sid).catch(() => undefined);
        }
      })
      .catch((e) => app.toast((e as Error).message));
    return section;
  }

  const screen: Screen = {
    el,
    show() {
      if (!loaded) {
        content.appendChild(h('div', { class: 'loading' }, h('div', { class: 'spinner' })));
        load().catch((e) => app.toast((e as Error).message));
      } else {
        // Nach dem Abspielen Fortschritt und „Gesehen“ neu laden
        app.api
          .item(item.Id)
          .then((it) => {
            item = it;
            render();
          })
          .catch(() => undefined);
      }
    },
  };
  return screen;
}

function metaRuntime(ep: Item): string {
  return runtime(ep.RunTimeTicks);
}

function uniq(a: string[]): string[] {
  return a.filter((v, i) => a.indexOf(v) === i);
}
