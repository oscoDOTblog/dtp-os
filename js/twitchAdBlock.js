import {
  formatVendoredDate,
  TWITCH_AD_BLOCK_RELEASES_URL,
  VENDORED_DATE,
  VENDORED_VERSION,
} from "./lib/twitchAdBlockMeta.js";
import { getTwitchAdBlockEnabled } from "./lib/twitchAdBlockSettings.js";
import { checkForVaftUpdate } from "./lib/twitchAdBlockUpdateClient.js";

function syncTwitchAdBlockInBackground(enabled) {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendMessage(
      { type: "dtp-twitch-adblock-sync", enabled },
      (response) => {
        if (chrome.runtime.lastError) {
          reject(chrome.runtime.lastError);
          return;
        }

        if (!response?.ok) {
          reject(new Error(response?.error || "Could not sync Twitch Ad Block."));
          return;
        }

        resolve(response.enabled);
      }
    );
  });
}

export function mountTwitchAdBlockTool(container, { showToast }) {
  const panel = document.createElement("div");
  panel.className = "tool-form-panel";

  const desc = document.createElement("p");
  desc.className = "tool-form-desc";
  desc.textContent =
    "Uses vaft to block live, replay, and overlay ads on Twitch. Video may go blank during an ad break if Twitch offers no clean stream. May conflict with 7TV, Purple AdBlock, or TTV-AB.";

  const enableRow = document.createElement("label");
  enableRow.className = "branding-enable-row";

  const enableInput = document.createElement("input");
  enableInput.type = "checkbox";
  enableInput.id = "twitch-ad-block-enabled";
  enableInput.disabled = true;

  const enableLabel = document.createElement("span");
  enableLabel.textContent = "Block Twitch ads";

  enableRow.append(enableInput, enableLabel);

  const statusEl = document.createElement("p");
  statusEl.className = "tool-form-desc twitch-ad-block-status";
  statusEl.textContent = "Loading Twitch Ad Block setting…";

  const updateStatusEl = document.createElement("p");
  updateStatusEl.className = "tool-form-desc twitch-ad-block-update-status";
  updateStatusEl.hidden = true;

  const footer = document.createElement("div");
  footer.className = "twitch-ad-block-footer";

  const versionEl = document.createElement("p");
  versionEl.className = "twitch-ad-block-meta";
  versionEl.textContent = `Engine: vaft ${VENDORED_VERSION}`;

  const updatedEl = document.createElement("p");
  updatedEl.className = "twitch-ad-block-meta";
  updatedEl.textContent = `Last updated: ${formatVendoredDate(VENDORED_DATE)}`;

  const upstreamLink = document.createElement("a");
  upstreamLink.className = "twitch-ad-block-link";
  upstreamLink.href = TWITCH_AD_BLOCK_RELEASES_URL;
  upstreamLink.target = "_blank";
  upstreamLink.rel = "noopener noreferrer";
  upstreamLink.textContent = "View releases";

  const checkBtn = document.createElement("button");
  checkBtn.type = "button";
  checkBtn.className = "tool-btn";
  checkBtn.textContent = "Check for updates";

  footer.append(versionEl, updatedEl, upstreamLink, checkBtn);

  const note = document.createElement("p");
  note.className = "tool-form-desc twitch-ad-block-note";
  note.textContent =
    "Ad blocking may violate Twitch ToS. Twitch Turbo is the official ad-free option.";

  panel.append(desc, enableRow, statusEl, updateStatusEl, footer, note);
  container.appendChild(panel);

  let isSaving = false;
  let isChecking = false;

  function setStatus(enabled) {
    enableInput.checked = enabled;
    statusEl.textContent = enabled
      ? "Enabled — reload open streams and pages with Twitch embeds to apply."
      : "Disabled — reload open streams and pages with Twitch embeds to stop blocking.";
  }

  async function applyEnabled(enabled) {
    isSaving = true;
    enableInput.disabled = true;

    try {
      const savedEnabled = await syncTwitchAdBlockInBackground(enabled);
      setStatus(savedEnabled);
      showToast(savedEnabled ? "Twitch Ad Block enabled." : "Twitch Ad Block disabled.");
    } catch (err) {
      const savedEnabled = await getTwitchAdBlockEnabled().catch(() => !enabled);
      setStatus(savedEnabled);
      showToast(err?.message || "Could not change Twitch Ad Block setting.", true);
    } finally {
      isSaving = false;
      enableInput.disabled = false;
    }
  }

  enableInput.addEventListener("change", () => {
    if (isSaving) {
      return;
    }
    applyEnabled(enableInput.checked);
  });

  checkBtn.addEventListener("click", async () => {
    if (isChecking) {
      return;
    }

    isChecking = true;
    checkBtn.disabled = true;
    checkBtn.textContent = "Checking…";
    updateStatusEl.hidden = true;
    updateStatusEl.textContent = "";

    try {
      const result = await checkForVaftUpdate();

      if (result.isNewer) {
        const releaseLink = upstreamLink.cloneNode();
        releaseLink.href = result.releaseUrl;
        releaseLink.textContent = result.latest;
        updateStatusEl.replaceChildren(
          "Upstream update available: ",
          releaseLink,
          ". Update dtp-os when it ships this version."
        );
        updateStatusEl.hidden = false;
        showToast(`Update available: ${result.latest}`);
        return;
      }

      showToast(`You're on the latest (${result.current}).`);
    } catch (err) {
      showToast(err?.message || "Could not check for updates.", true);
    } finally {
      isChecking = false;
      checkBtn.disabled = false;
      checkBtn.textContent = "Check for updates";
    }
  });

  getTwitchAdBlockEnabled()
    .then((enabled) => {
      setStatus(enabled);
      enableInput.disabled = false;
    })
    .catch(() => {
      statusEl.textContent = "Could not load the setting. Reopen the popup to retry.";
    });

  return () => {};
}
