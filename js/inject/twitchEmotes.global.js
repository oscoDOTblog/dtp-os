(() => {
  "use strict";

  const chatInputSelector = '[data-a-target="chat-input"][contenteditable="true"]';
  const sendButtonSelector = '[data-a-target="chat-send-button"]';
  const chatFeedSelector = ".chat-scrollable-area__message-container";
  let pathname = location.pathname;
  let pickerView;
  let chatView;
  let currentCatalog;
  let catalogRequest;

  function requestCatalog() {
    if (!catalogRequest) {
      const request = chrome.runtime.sendMessage({ type: "dtp-twitch-emotes-catalog" }).then((response) => {
        if (!response?.ok) throw new Error(response?.error);
        if (catalogRequest === request && pathname === location.pathname) {
          currentCatalog = response;
          chatView?.setEmotes(response.emotes);
        }
        return response;
      }).finally(() => {
        if (catalogRequest === request) catalogRequest = null;
      });
      catalogRequest = request;
    }
    return catalogRequest;
  }

  function mountPicker(editor, sendButton) {
    const controller = new AbortController();
    const { signal } = controller;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "dtp-7tv-launcher";
    button.textContent = "7TV";
    button.setAttribute("aria-label", "7TV emotes");
    button.setAttribute("aria-expanded", "false");
    button.setAttribute("aria-haspopup", "dialog");

    const picker = document.createElement("section");
    picker.id = "dtp-7tv-picker";
    picker.className = "dtp-7tv-picker";
    picker.popover = "auto";
    picker.setAttribute("role", "dialog");
    picker.setAttribute("aria-labelledby", "dtp-7tv-heading");
    button.popoverTargetElement = picker;
    button.setAttribute("aria-controls", picker.id);

    const header = document.createElement("header");
    header.className = "dtp-7tv-header";
    const heading = document.createElement("h2");
    heading.id = "dtp-7tv-heading";
    heading.textContent = "7TV emotes";
    const close = document.createElement("button");
    close.type = "button";
    close.textContent = "Close";
    function dismiss() {
      picker.hidePopover();
      button.focus({ preventScroll: true });
    }
    close.addEventListener("click", dismiss);
    header.append(heading, close);

    const search = document.createElement("input");
    search.type = "search";
    search.placeholder = "Search by emote name";
    search.setAttribute("aria-label", "Search 7TV emotes");
    search.autofocus = true;
    const status = document.createElement("p");
    status.className = "dtp-7tv-status";
    status.setAttribute("role", "status");
    const results = document.createElement("div");
    results.className = "dtp-7tv-results";
    picker.append(header, search, status, results);

    let emotes;
    let partial = false;
    let savedRange;
    let loadId = 0;

    function rememberSelection() {
      if (document.activeElement !== editor) return;
      const selection = document.getSelection();
      if (!selection.rangeCount) return;
      const range = selection.getRangeAt(0);
      if (editor.contains(range.commonAncestorContainer)) savedRange = range.cloneRange();
    }

    function insertEmote(name) {
      if (!editor.isConnected || !editor.isContentEditable) return;
      const range = savedRange && editor.contains(savedRange.commonAncestorContainer)
        ? savedRange.cloneRange()
        : document.createRange();
      if (!editor.contains(range.commonAncestorContainer)) {
        range.selectNodeContents(editor);
        range.collapse(false);
      }
      if (range.endContainer.nodeType === Node.TEXT_NODE &&
          range.endContainer.data[range.endOffset] === " ") {
        range.setEnd(range.endContainer, range.endOffset + 1);
      }

      const before = range.cloneRange();
      before.selectNodeContents(editor);
      before.setEnd(range.startContainer, range.startOffset);
      const after = range.cloneRange();
      after.selectNodeContents(editor);
      after.setStart(range.endContainer, range.endOffset);
      const preceding = before.toString().replaceAll("\uFEFF", "");
      const following = after.toString().replaceAll("\uFEFF", "");
      const prefix = preceding && !/\s$/.test(preceding) ? " " : "";
      const suffix = /^\s/.test(following) ? "" : " ";

      editor.focus({ preventScroll: true });
      const selection = document.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      // Native editing updates Slate's model and undo history. Direct DOM text
      // writes don't reliably update the draft Twitch uses when sending a message.
      if (document.execCommand("insertText", false, `${prefix}${name}${suffix}`)) {
        picker.hidePopover();
      } else {
        search.focus({ preventScroll: true });
        status.textContent = "Couldn’t insert the emote in this chat.";
      }
    }

    function renderResults() {
      if (!emotes) return;
      const query = search.value.trim().toLowerCase();
      const matches = emotes.filter(({ name }) => name.toLowerCase().includes(query));
      results.replaceChildren();
      results.scrollTop = 0;
      for (const scope of ["Channel", "Global"]) {
        const group = matches.filter((emote) => emote.scope === scope);
        if (!group.length) continue;
        const title = document.createElement("h3");
        title.textContent = scope === "Channel" ? "This channel" : "Global";
        const grid = document.createElement("div");
        grid.className = "dtp-7tv-grid";
        for (const [index, { name, imageUrl }] of group.entries()) {
          const option = document.createElement("button");
          option.type = "button";
          option.dataset.dtpEmoteName = name;
          option.title = name;
          const image = document.createElement("img");
          image.alt = "";
          image.src = imageUrl;
          image.loading = index < 12 ? "eager" : "lazy";
          image.decoding = "async";
          image.referrerPolicy = "no-referrer";
          const label = document.createElement("span");
          label.textContent = name;
          option.append(image, label);
          grid.append(option);
        }
        results.append(title, grid);
      }
      status.textContent = matches.length
        ? `${matches.length} ${matches.length === 1 ? "emote" : "emotes"}${partial ? " · Some emotes couldn’t load" : ""}`
        : "No matching emotes.";
    }

    async function loadEmotes() {
      const id = ++loadId;
      emotes = null;
      results.replaceChildren();
      status.textContent = "Loading 7TV emotes…";
      try {
        const response = await requestCatalog();
        if (id !== loadId || signal.aborted) return;
        emotes = response.emotes.toSorted((first, second) => first.name.localeCompare(second.name));
        partial = response.partial;
        renderResults();
      } catch {
        if (id === loadId && !signal.aborted) {
          status.textContent = "Couldn’t load 7TV emotes. Reopen the picker to retry.";
        }
      }
    }

    function positionPicker() {
      const anchor = button.getBoundingClientRect();
      const gutter = 8;
      const gap = 6;
      const width = Math.min(320, window.innerWidth - gutter * 2);
      const above = anchor.top - gap - gutter;
      const below = window.innerHeight - anchor.bottom - gap - gutter;
      const openAbove = above >= Math.min(280, below);
      picker.style.left = `${Math.max(gutter, Math.min(anchor.right - width, window.innerWidth - width - gutter))}px`;
      picker.style.maxHeight = `${Math.max(0, openAbove ? above : below)}px`;
      picker.style.top = openAbove ? "auto" : `${anchor.bottom + gap}px`;
      picker.style.bottom = openAbove ? `${window.innerHeight - anchor.top + gap}px` : "auto";
    }

    document.addEventListener("selectionchange", rememberSelection, { signal });
    button.addEventListener("pointerdown", rememberSelection);
    window.addEventListener("resize", () => {
      if (picker.matches(":popover-open")) positionPicker();
    }, { signal });
    picker.addEventListener("beforetoggle", (event) => {
      const opening = event.newState === "open";
      button.setAttribute("aria-expanded", String(opening));
      if (opening) positionPicker();
    });
    picker.addEventListener("toggle", (event) => {
      if (event.newState === "open") {
        search.focus({ preventScroll: true });
        loadEmotes();
      }
    });
    picker.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && !event.isComposing) {
        event.preventDefault();
        event.stopPropagation();
        dismiss();
      }
    });
    search.addEventListener("input", renderResults);
    search.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.isComposing) {
        event.preventDefault();
        event.stopPropagation();
        results.querySelector("button")?.click();
      }
    });
    results.addEventListener("click", (event) => {
      const name = event.target.closest("[data-dtp-emote-name]")?.dataset.dtpEmoteName;
      if (name) insertEmote(name);
    });

    sendButton.before(button);
    document.body.append(picker);
    return {
      editor, sendButton, button,
      remove() {
        controller.abort();
        button.remove();
        picker.remove();
      },
    };
  }

  function syncChat() {
    if (pathname !== location.pathname) {
      pathname = location.pathname;
      pickerView?.remove();
      chatView?.remove();
      pickerView = null;
      chatView = null;
      currentCatalog = null;
      catalogRequest = null;
    }

    if (!chatView?.container.isConnected) {
      chatView?.remove();
      const container = document.querySelector(chatFeedSelector);
      chatView = container ? globalThis.DtpTwitchEmoteChat.mount(container) : null;
      if (chatView) {
        if (currentCatalog) chatView.setEmotes(currentCatalog.emotes);
        // Leave messages as text if the API is down. Opening the picker also
        // requests the catalog, so it can retry without reloading the page.
        requestCatalog().catch(() => {});
      }
    }

    if (!pickerView?.button.isConnected || !pickerView.editor.isConnected || !pickerView.sendButton.isConnected) {
      pickerView?.remove();
      const editor = document.querySelector(chatInputSelector);
      const sendButton = editor?.closest(".chat-input")?.querySelector(sendButtonSelector);
      pickerView = sendButton ? mountPicker(editor, sendButton) : null;
    }
  }

  new MutationObserver(syncChat).observe(document.body, { childList: true, subtree: true });
  syncChat();
})();
