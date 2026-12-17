// Karten (Poster, Vorschaubilder, Personen) und waagerechte Reihen.

import type { Item, Person } from '../api.ts';
import { app } from '../app.ts';
import { h, lazyImage } from '../dom.ts';
import { episodeCode, joinMeta } from '../format.ts';

export type CardKind = 'poster' | 'thumb' | 'person' | 'square';

export type CardEl = HTMLElement & { _item?: Item };

const SIZES: Record<CardKind, { w: number; h: number }> = {
  poster: { w: 220, h: 330 },
  thumb: { w: 384, h: 216 },
  person: { w: 180, h: 180 },
  square: { w: 260, h: 260 },
};

/** Bild-URL passend zur Kartenart, mit sinnvollen Ausweichbildern. */
export function cardImage(item: Item, kind: CardKind): string | null {
  const api = app.api;
  const tags = item.ImageTags || {};
  const size = SIZES[kind];
  if (kind === 'thumb') {
    const w = Math.round(size.w * 1.25);
    if (item.Type === 'Episode' && tags.Primary) return api.imageUrl(item.Id, 'Primary', tags.Primary, { w });
    if (tags.Thumb) return api.imageUrl(item.Id, 'Thumb', tags.Thumb, { w });
    if (item.BackdropImageTags?.length) return api.imageUrl(item.Id, 'Backdrop', item.BackdropImageTags[0], { w });
    if (item.ParentThumbItemId && item.ParentThumbImageTag)
      return api.imageUrl(item.ParentThumbItemId, 'Thumb', item.ParentThumbImageTag, { w });
    if (item.ParentBackdropItemId && item.ParentBackdropImageTags?.length)
      return api.imageUrl(item.ParentBackdropItemId, 'Backdrop', item.ParentBackdropImageTags[0], { w });
    if (tags.Primary) return api.imageUrl(item.Id, 'Primary', tags.Primary, { w });
    return null;
  }
  const hgt = Math.round(size.h * 1.25);
  if (tags.Primary) return api.imageUrl(item.Id, 'Primary', tags.Primary, { h: hgt });
  if (item.Type === 'Episode' && item.SeriesId && item.SeriesPrimaryImageTag)
    return api.imageUrl(item.SeriesId, 'Primary', item.SeriesPrimaryImageTag, { h: hgt });
  return null;
}

/** Großes Hintergrundbild eines Titels (oder seiner Serie). */
export function backdropUrl(item: Item, w = 1920): string | null {
  if (item.BackdropImageTags?.length) return app.api.imageUrl(item.Id, 'Backdrop', item.BackdropImageTags[0], { w });
  if (item.ParentBackdropItemId && item.ParentBackdropImageTags?.length)
    return app.api.imageUrl(item.ParentBackdropItemId, 'Backdrop', item.ParentBackdropImageTags[0], { w });
  if (item.ImageTags?.Thumb) return app.api.imageUrl(item.Id, 'Thumb', item.ImageTags.Thumb, { w });
  return null;
}

export function logoUrl(item: Item): string | null {
  if (item.ImageTags?.Logo) return app.api.imageUrl(item.Id, 'Logo', item.ImageTags.Logo, { h: 200 });
  if (item.ParentLogoItemId && item.ParentLogoImageTag)
    return app.api.imageUrl(item.ParentLogoItemId, 'Logo', item.ParentLogoImageTag, { h: 200 });
  return null;
}

export function cardTitle(item: Item): { title: string; sub: string } {
  if (item.Type === 'Episode') {
    return {
      title: item.SeriesName || item.Name,
      sub: joinMeta([episodeCode(item.ParentIndexNumber, item.IndexNumber), item.Name]),
    };
  }
  if (item.Type === 'Series') {
    const end = item.EndDate ? new Date(item.EndDate).getFullYear() : null;
    const years = item.ProductionYear
      ? item.Status === 'Continuing'
        ? `${item.ProductionYear} –`
        : end && end !== item.ProductionYear
          ? `${item.ProductionYear} – ${end}`
          : String(item.ProductionYear)
      : '';
    return { title: item.Name, sub: years };
  }
  return { title: item.Name, sub: item.ProductionYear ? String(item.ProductionYear) : '' };
}

export function progressOf(item: Item): number {
  const ud = item.UserData;
  if (!ud) return 0;
  if (ud.PlayedPercentage) return ud.PlayedPercentage;
  if (ud.PlaybackPositionTicks && item.RunTimeTicks) return (ud.PlaybackPositionTicks / item.RunTimeTicks) * 100;
  return 0;
}

export function card(item: Item, kind: CardKind, onEnter: (item: Item) => void): CardEl {
  const size = SIZES[kind];
  const img = h('div', { class: 'card-img', style: { width: size.w + 'px', height: size.h + 'px' } });
  lazyImage(img, cardImage(item, kind));
  if (!img.dataset.src) img.appendChild(h('div', { class: 'card-fallback' }, item.Name));
  const { title, sub } = cardTitle(item);
  const pct = progressOf(item);
  if (pct > 0 && pct < 100) {
    img.appendChild(h('div', { class: 'progress' }, h('div', { style: { width: pct + '%' } })));
  }
  if (item.UserData?.Played) img.appendChild(h('div', { class: 'badge played' }, '✓'));
  else if (item.UserData?.UnplayedItemCount) img.appendChild(h('div', { class: 'badge' }, String(item.UserData.UnplayedItemCount)));
  const el = h(
    'div',
    { class: `card ${kind} focusable`, style: { width: size.w + 'px' }, onclick: () => onEnter(item) },
    img,
    h('div', { class: 'card-title' }, title),
    sub ? h('div', { class: 'card-sub' }, sub) : null,
  ) as CardEl;
  el._item = item;
  return el;
}

export function personCard(p: Person, onEnter: (p: Person) => void): HTMLElement {
  const img = h('div', { class: 'card-img round', style: { width: '180px', height: '180px' } });
  if (p.PrimaryImageTag) lazyImage(img, app.api.imageUrl(p.Id, 'Primary', p.PrimaryImageTag, { h: 240 }));
  else img.appendChild(h('div', { class: 'card-fallback initials' }, initials(p.Name)));
  return h(
    'div',
    { class: 'card person focusable', style: { width: '180px' }, onclick: () => onEnter(p) },
    img,
    h('div', { class: 'card-title' }, p.Name),
    p.Role ? h('div', { class: 'card-sub' }, p.Role) : null,
  );
}

function initials(name: string): string {
  return name
    .split(/\s+/)
    .slice(0, 2)
    .map((s) => s[0] || '')
    .join('')
    .toUpperCase();
}

/** Reihe mit Überschrift; die Karten scrollen waagerecht. */
export function row(title: string, cards: HTMLElement[], extraClass = ''): HTMLElement {
  return h(
    'section',
    { class: 'row ' + extraClass, 'data-scroll-anchor': true },
    h('h2', { class: 'row-title' }, title),
    h('div', { class: 'row-cards hscroll', 'data-nav': 'row' }, cards),
  );
}
