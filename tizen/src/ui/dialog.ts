// Auswahlmenüs und Rückfragen als Ebene über dem Bildschirm.

import { app, type Layer } from '../app.ts';
import { button, h, icon } from '../dom.ts';

export interface MenuOption {
  label: string;
  sub?: string;
  checked?: boolean;
  action: () => void;
}

/** Seitliche Liste zum Auswählen (Tonspur, Untertitel, Sortierung ...). */
export function menu(title: string, options: MenuOption[], onClose?: () => void): Layer {
  let layer: Layer;
  const items = options.map((o) =>
    h(
      'div',
      {
        class: 'menu-item focusable' + (o.checked ? ' checked' : ''),
        'data-autofocus': o.checked || undefined,
        onclick: () => {
          app.closeLayer(layer);
          o.action();
        },
      },
      h('span', { class: 'menu-check' }, o.checked ? icon('check') : null),
      h('span', { class: 'menu-label' }, o.label, o.sub ? h('span', { class: 'menu-sub' }, o.sub) : null),
    ),
  );
  const el = h(
    'div',
    { class: 'layer sheet-backdrop' },
    h(
      'div',
      { class: 'sheet' },
      h('h2', { class: 'sheet-title' }, title),
      h('div', { class: 'sheet-list vscroll', 'data-nav': 'column', 'data-pad': '60' }, items),
    ),
  );
  layer = { el, onClose };
  app.openLayer(layer);
  return layer;
}

export interface ConfirmButton {
  label: string;
  primary?: boolean;
  action?: () => void;
}

/** Rückfrage in der Bildschirmmitte. Zurück schließt ohne Aktion. */
export function confirmDialog(title: string, text: string, buttons: ConfirmButton[], onClose?: () => void): Layer {
  let layer: Layer;
  const btns = buttons.map((b, i) =>
    button(
      b.label,
      () => {
        app.closeLayer(layer);
        b.action?.();
      },
      { primary: b.primary, autofocus: i === 0 },
    ),
  );
  const el = h(
    'div',
    { class: 'layer dialog-backdrop' },
    h(
      'div',
      { class: 'dialog' },
      h('h2', null, title),
      text ? h('p', null, text) : null,
      h('div', { class: 'dialog-buttons', 'data-nav': 'row' }, btns),
    ),
  );
  layer = { el, onClose };
  app.openLayer(layer);
  return layer;
}
