const API_URL = "https://api.7tv.app/v3";
const CACHE_DURATION_MS = 5 * 60 * 1000;
const setCache = new Map();

async function readTwitchChannelId() {
  // This runs in the Twitch frame's MAIN world. The chat room already has the
  // public channel ID in its React props, so no Twitch login is needed.
  const pathname = location.pathname;
  const [, route, subroute] = pathname.toLowerCase().split("/");
  const login = route === "popout" || route === "embed" ? subroute : route;
  if (!login) return null;

  // The composer can mount before Twitch finishes setting the channel props.
  for (let attempt = 0; attempt < 6 && location.pathname === pathname; attempt += 1) {
    const nodes = [
      document.querySelector('[data-a-target="chat-input"]'),
      document.querySelector(".chat-room__content"),
    ];
    for (const node of nodes) {
      const fiberKey = node && Object.keys(node).find((key) => key.startsWith("__reactFiber$"));
      for (let fiber = node?.[fiberKey]; fiber; fiber = fiber.return) {
        const { channelID, channelLogin } = fiber.memoizedProps ?? {};
        if (typeof channelLogin === "string" && channelLogin.toLowerCase() === login &&
            /^\d{1,20}$/.test(channelID)) return String(channelID);
      }
    }
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  return null;
}

function normalizeEmotes(emotes) {
  if (!Array.isArray(emotes)) throw new Error("7TV returned an invalid emote set.");

  return emotes.flatMap((emote) => {
    const { id, name, data, flags } = emote ?? {};
    if (typeof id !== "string" || !/^(?:[a-f0-9]{24}|[0-9A-Z]{26})$/i.test(id) ||
        typeof name !== "string" || !/^\S{1,100}$/.test(name)) {
      return [];
    }

    const files = data?.host?.files;
    const preview = Array.isArray(files) && files.find((file) => file?.name === "2x.webp");
    if (!preview) return [];
    const base = `https://cdn.7tv.app/emote/${id}/`;
    const file = preview.static_name === "2x_static.webp" ? preview.static_name : preview.name;
    return [{
      name,
      imageUrl: base + file,
      animatedUrl: base + preview.name,
      // 7TV uses the low bit of the active emote flags for zero-width overlays.
      overlay: (flags & 1) !== 0,
    }];
  });
}

function loadEmoteSet(channelId) {
  const cached = setCache.get(channelId);
  if (cached && cached.expiresAt > Date.now()) return cached.result;

  const path = channelId ? `users/twitch/${channelId}` : "emote-sets/global";
  const result = (async () => {
    const response = await fetch(`${API_URL}/${path}`, {
      credentials: "omit",
      signal: AbortSignal.timeout(8000),
    });
    if (channelId && response.status === 404) return [];
    if (!response.ok) throw new Error(`7TV returned HTTP ${response.status}.`);

    const payload = await response.json();
    const set = channelId ? payload.emote_set : payload;
    return set == null && channelId ? [] : normalizeEmotes(set.emotes);
  })();
  // Bound the cache even if viewers switch through many channels.
  setCache.delete(channelId);
  if (setCache.size >= 32) setCache.delete(setCache.keys().next().value);
  setCache.set(channelId, { expiresAt: Date.now() + CACHE_DURATION_MS, result });
  result.catch(() => {
    if (setCache.get(channelId)?.result === result) setCache.delete(channelId);
  });
  return result;
}

export async function getTwitchEmoteCatalog(sender) {
  if (sender.tab?.id == null || !/^https:\/\/(?:www\.)?twitch\.tv\//.test(sender.url ?? "")) {
    throw new Error("7TV emotes are available in Twitch chat.");
  }

  const globalSet = loadEmoteSet(null);
  const channelSet = chrome.scripting.executeScript({
    target: { tabId: sender.tab.id, frameIds: [sender.frameId ?? 0] },
    world: "MAIN",
    func: readTwitchChannelId,
  }).then(([frame]) => {
    const channelId = frame?.result;
    return typeof channelId === "string" && /^\d{1,20}$/.test(channelId)
      ? loadEmoteSet(channelId)
      : [];
  });

  const [globalResult, channelResult] = await Promise.allSettled([globalSet, channelSet]);
  const global = globalResult.value ?? [];
  const channel = channelResult.value ?? [];
  if (!global.length && !channel.length &&
      (globalResult.status === "rejected" || channelResult.status === "rejected")) {
    throw new Error("Couldn’t load 7TV emotes. Reopen the picker to retry.");
  }

  const emotes = new Map(global.map((emote) => [emote.name, { ...emote, scope: "Global" }]));
  for (const emote of channel) {
    emotes.set(emote.name, { ...emote, scope: "Channel" });
  }
  return {
    emotes: [...emotes.values()],
    partial: globalResult.status === "rejected" || channelResult.status === "rejected",
  };
}
