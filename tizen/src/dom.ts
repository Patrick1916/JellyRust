// Kleine Helfer zum Bauen der Oberfläche ohne Framework.

import { ICONS, type IconName } from './icons.ts';

type Child = Node | string | number | null | undefined | false;
type Props = {
  [key: string]: unknown;
  class?: string;
  style?: Partial<CSSStyleDeclaration> | string;
  dataset?: Record<string, string>;
};

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props | null = null,
  ...children: (Child | Child[])[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  if (props) {
    for (const key of Object.keys(props)) {
      const v = props[key];
      if (v === undefined || v === null || v === false) continue;
      if (key === 'class') el.className = String(v);
      else if (key === 'style') {
        if (typeof v === 'string') el.setAttribute('style', v);
        else Object.assign(el.style, v);
      } else if (key === 'dataset') Object.assign(el.dataset, v as Record<string, string>);
      else if (key.startsWith('on') && typeof v === 'function') {
        el.addEventListener(key.slice(2).toLowerCase(), v as EventListener);
      } else if (key === 'text') el.textContent = String(v);
      else if (key in el && typeof v !== 'string') (el as unknown as Record<string, unknown>)[key] = v;
      else el.setAttribute(key, v === true ? '' : String(v));
    }
  }
  append(el, children);
  return el;
}

function append(el: Node, children: (Child | Child[])[]): void {
  for (const c of children) {
    if (Array.isArray(c)) append(el, c);
    else if (c === null || c === undefined || c === false) continue;
    else el.appendChild(typeof c === 'object' ? c : document.createTextNode(String(c)));
  }
}

export function clear(el: Node): void {
  while (el.firstChild) el.removeChild(el.firstChild);
}

export function icon(name: IconName, cls = ''): HTMLElement {
  const span = document.createElement('span');
  span.className = 'icon ' + cls;
  span.innerHTML = ICONS[name].replace(/#ffffff/gi, 'currentColor');
  return span;
}

/** Fokussierbarer Knopf mit optionalem Symbol. */
export function button(
  label: string,
  onClick: () => void,
  opts: { icon?: IconName; primary?: boolean; cls?: string; autofocus?: boolean } = {},
): HTMLButtonElement {
  const b = h(
    'button',
    {
      class: `btn focusable${opts.primary ? ' primary' : ''}${opts.cls ? ' ' + opts.cls : ''}${label ? '' : ' icon-only'}`,
      type: 'button',
      onclick: onClick,
      'data-autofocus': opts.autofocus || undefined,
    },
    opts.icon ? icon(opts.icon) : null,
    label ? h('span', { class: 'label' }, label) : null,
  );
  return b;
}

/** Bild erst laden, wenn es in die Nähe des sichtbaren Bereichs kommt. */
let observer: IntersectionObserver | null = null;
export function lazyImage(el: HTMLElement, url: string | null): void {
  if (!url) return;
  el.dataset.src = url;
  if (typeof IntersectionObserver === 'undefined') {
    loadBg(el);
    return;
  }
  if (!observer) {
    observer = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) {
            observer!.unobserve(e.target);
            loadBg(e.target as HTMLElement);
          }
        }
      },
      { rootMargin: '600px 900px' },
    );
  }
  observer.observe(el);
}

function loadBg(el: HTMLElement): void {
  const url = el.dataset.src;
  if (!url) return;
  const img = new Image();
  img.onload = () => {
    el.style.backgroundImage = `url("${url}")`;
    el.classList.add('loaded');
  };
  img.src = url;
}
