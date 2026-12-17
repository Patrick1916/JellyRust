// Symbole der Desktop-App (Material Icons), beim Bauen eingebettet.

import addSvg from '../../app/ui/icons/add.svg';
import arrowBackSvg from '../../app/ui/icons/arrow-back.svg';
import audioSvg from '../../app/ui/icons/audio.svg';
import chaptersSvg from '../../app/ui/icons/chapters.svg';
import checkSvg from '../../app/ui/icons/check.svg';
import chevronLeftSvg from '../../app/ui/icons/chevron-left.svg';
import chevronRightSvg from '../../app/ui/icons/chevron-right.svg';
import closeSvg from '../../app/ui/icons/close.svg';
import deleteSvg from '../../app/ui/icons/delete.svg';
import devicesSvg from '../../app/ui/icons/devices.svg';
import downloadSvg from '../../app/ui/icons/download.svg';
import editSvg from '../../app/ui/icons/edit.svg';
import favoriteSvg from '../../app/ui/icons/favorite.svg';
import favoriteBorderSvg from '../../app/ui/icons/favorite-border.svg';
import filterSvg from '../../app/ui/icons/filter.svg';
import folderSvg from '../../app/ui/icons/folder.svg';
import forwardSvg from '../../app/ui/icons/forward.svg';
import fullscreenSvg from '../../app/ui/icons/fullscreen.svg';
import fullscreenExitSvg from '../../app/ui/icons/fullscreen-exit.svg';
import historySvg from '../../app/ui/icons/history.svg';
import homeSvg from '../../app/ui/icons/home.svg';
import keyboardSvg from '../../app/ui/icons/keyboard.svg';
import logoutSvg from '../../app/ui/icons/logout.svg';
import movieSvg from '../../app/ui/icons/movie.svg';
import openFullSvg from '../../app/ui/icons/open-full.svg';
import pauseSvg from '../../app/ui/icons/pause.svg';
import pipSvg from '../../app/ui/icons/pip.svg';
import playSvg from '../../app/ui/icons/play.svg';
import playlistSvg from '../../app/ui/icons/playlist.svg';
import playlistAddSvg from '../../app/ui/icons/playlist-add.svg';
import refreshSvg from '../../app/ui/icons/refresh.svg';
import replaySvg from '../../app/ui/icons/replay.svg';
import restartSvg from '../../app/ui/icons/restart.svg';
import searchSvg from '../../app/ui/icons/search.svg';
import settingsSvg from '../../app/ui/icons/settings.svg';
import skipNextSvg from '../../app/ui/icons/skip-next.svg';
import starSvg from '../../app/ui/icons/star.svg';
import subtitlesSvg from '../../app/ui/icons/subtitles.svg';
import tvSvg from '../../app/ui/icons/tv.svg';
import volumeOffSvg from '../../app/ui/icons/volume-off.svg';
import volumeUpSvg from '../../app/ui/icons/volume-up.svg';

export const ICONS = {
  'add': addSvg,
  'arrow-back': arrowBackSvg,
  'audio': audioSvg,
  'chapters': chaptersSvg,
  'check': checkSvg,
  'chevron-left': chevronLeftSvg,
  'chevron-right': chevronRightSvg,
  'close': closeSvg,
  'delete': deleteSvg,
  'devices': devicesSvg,
  'download': downloadSvg,
  'edit': editSvg,
  'favorite': favoriteSvg,
  'favorite-border': favoriteBorderSvg,
  'filter': filterSvg,
  'folder': folderSvg,
  'forward': forwardSvg,
  'fullscreen': fullscreenSvg,
  'fullscreen-exit': fullscreenExitSvg,
  'history': historySvg,
  'home': homeSvg,
  'keyboard': keyboardSvg,
  'logout': logoutSvg,
  'movie': movieSvg,
  'open-full': openFullSvg,
  'pause': pauseSvg,
  'pip': pipSvg,
  'play': playSvg,
  'playlist': playlistSvg,
  'playlist-add': playlistAddSvg,
  'refresh': refreshSvg,
  'replay': replaySvg,
  'restart': restartSvg,
  'search': searchSvg,
  'settings': settingsSvg,
  'skip-next': skipNextSvg,
  'star': starSvg,
  'subtitles': subtitlesSvg,
  'tv': tvSvg,
  'volume-off': volumeOffSvg,
  'volume-up': volumeUpSvg,
};

export type IconName = keyof typeof ICONS;
