// Großes Hintergrundbild mit Titel, Eckdaten und Beschreibung des gewählten
// Titels (Startseite und Details).

import type { Item } from '../api.ts';
import { h, clear } from '../dom.ts';
import { episodeCode, joinMeta, runtime } from '../format.ts';
import { backdropUrl, logoUrl } from './cards.ts';

export interface Hero {
  bg: HTMLElement;
  el: HTMLElement;
  set(item: Item): void;
}

export function metaLine(item: Item): string {
  const year =
    item.Type === 'Series' && item.ProductionYear
      ? item.Status === 'Continuing'
        ? `${item.ProductionYear} –`
        : String(item.ProductionYear)
      : item.ProductionYear;
  return joinMeta([
    item.Type === 'Episode' ? episodeCode(item.ParentIndexNumber, item.IndexNumber) : null,
    year,
    item.Type !== 'Series' ? runtime(item.RunTimeTicks) : null,
    item.OfficialRating,
    item.CommunityRating ? '★ ' + item.CommunityRating.toFixed(1) : null,
  ]);
}

/** Zwei Bildebenen, damit der Wechsel weich überblendet. */
export function backdropLayer(): { el: HTMLElement; set(url: string | null): void } {
  const a = h('div', { class: 'bg-img' });
  const b = h('div', { class: 'bg-img' });
  const el = h('div', { class: 'bg' }, a, b, h('div', { class: 'bg-shade' }));
  let front = a;
  let current = '';
  let token = 0;
  return {
    el,
    set(url) {
      if ((url || '') === current) return;
      current = url || '';
      const my = ++token;
      const back = front === a ? b : a;
      const swap = () => {
        if (my !== token) return;
        back.style.backgroundImage = url ? `url("${url}")` : 'none';
        back.classList.add('show');
        front.classList.remove('show');
        front = back;
      };
      if (!url) return swap();
      const img = new Image();
      img.onload = swap;
      img.onerror = swap;
      img.src = url;
    },
  };
}

export function hero(): Hero {
  const layer = backdropLayer();
  const titleEl = h('div', { class: 'hero-title' });
  const metaEl = h('div', { class: 'hero-meta' });
  const overviewEl = h('div', { class: 'hero-overview' });
  const el = h('div', { class: 'hero' }, titleEl, metaEl, overviewEl);
  let timer = 0;
  let shown = '';
  return {
    bg: layer.el,
    el,
    set(item) {
      if (shown === item.Id) return;
      shown = item.Id;
      clearTimeout(timer);
      timer = window.setTimeout(() => {
        clear(titleEl);
        const logo = logoUrl(item);
        const name = item.Type === 'Episode' ? item.SeriesName || item.Name : item.Name;
        if (logo) titleEl.appendChild(h('img', { class: 'hero-logo', src: logo, alt: name }));
        else titleEl.appendChild(h('h1', null, name));
        const meta = metaLine(item);
        metaEl.textContent = item.Type === 'Episode' ? joinMeta([meta, item.Name]) : meta;
        overviewEl.textContent = item.Overview || '';
        layer.set(backdropUrl(item));
      }, 120);
    },
  };
}
