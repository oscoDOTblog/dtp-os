import { syncRegisteredContentScript } from "./contentScriptRegistration.js";

export const YOUTUBE_WATCH_PLAYLIST_KEY = "youtubeWatchPlaylistEnabled";

export async function getYoutubeWatchPlaylistEnabled() {
  const settings = await chrome.storage.local.get(YOUTUBE_WATCH_PLAYLIST_KEY);
  return settings[YOUTUBE_WATCH_PLAYLIST_KEY] === true;
}

export function syncYoutubeWatchPlaylistRegistration(enabled) {
  return syncRegisteredContentScript({
    id: "dtp-youtube-watch-playlist",
    enabled,
    definition: {
      matches: ["https://www.youtube.com/*"],
      js: ["js/inject/youtubeWatchPlaylist.global.js"],
      css: ["css/youtubeWatchPlaylist.css"],
      runAt: "document_idle",
      world: "MAIN",
      allFrames: false,
      persistAcrossSessions: true,
    },
  });
}
