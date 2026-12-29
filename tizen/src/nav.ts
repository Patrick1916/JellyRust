// Wohin ein Titel führt: Details, Ordneransicht, Person oder direkt in den Player.

import type { Item, Person } from './api.ts';
import { app } from './app.ts';
import { detailScreen } from './screens/detail.ts';
import { libraryScreen } from './screens/library.ts';
import { playerScreen, type PlayOptions } from './screens/player.ts';

const FOLDER_TYPES = ['BoxSet', 'Folder', 'CollectionFolder', 'Playlist', 'UserView'];

/** `unplayed`: eine Sammlung gleich nur mit ungesehenen Titeln öffnen. */
export function openItem(item: Item, unplayed = false): void {
  if (item.Type === 'Person') {
    openPerson({ Id: item.Id, Name: item.Name, PrimaryImageTag: item.ImageTags?.Primary });
    return;
  }
  if (FOLDER_TYPES.indexOf(item.Type) >= 0) {
    app.push(libraryScreen({ parent: item, unplayed }));
    return;
  }
  app.push(detailScreen(item));
}

export function openPerson(p: Person): void {
  app.push(libraryScreen({ person: p }));
}

/** Abspielen; Serien und Staffeln starten mit der nächsten offenen Folge. */
export async function playItem(item: Item, opts: PlayOptions = {}): Promise<void> {
  try {
    if (item.Type === 'Series' || item.Type === 'Season') {
      const seriesId = item.Type === 'Series' ? item.Id : item.SeriesId!;
      const next = await app.api.nextUp(1, seriesId);
      let ep = next.Items[0];
      if (!ep) {
        const all = await app.api.episodes(seriesId, item.Type === 'Season' ? item.Id : undefined);
        ep = all.Items.find((e) => !e.UserData?.Played) || all.Items[0];
      }
      if (!ep) {
        app.toast('Keine Folgen gefunden.');
        return;
      }
      item = ep;
    } else if (FOLDER_TYPES.indexOf(item.Type) >= 0) {
      openItem(item);
      return;
    }
    app.push(playerScreen(item, opts));
  } catch (e) {
    app.toast((e as Error).message);
  }
}
