import { createCossSwitchField, setCossSwitchChecked } from "./lib/cossSwitch.js";
import { getYoutubeWatchPlaylistEnabled } from "./lib/youtubeWatchPlaylistRegistration.js";

export function createYoutubeWatchPlaylistSettingsPanel({ id, setStatus }) {
  const panel = document.createElement("section");
  panel.className = "settings-section-panel";

  const { field, control, setDisabled } = createCossSwitchField({
    id,
    label: "Custom YouTube playlist panel",
    description: "Adds Reverse order on YouTube watch pages. Refresh open YouTube tabs after changing this setting.",
    async onChange(enabled) {
      setDisabled(true);
      try {
        const result = await chrome.runtime.sendMessage({
          type: "dtp-youtube-watch-playlist-set",
          enabled,
        });
        if (!result?.ok) throw new Error(result?.error || "Could not update YouTube playlist settings.");
        setStatus?.("Refresh open YouTube tabs to apply the change.");
      } catch (error) {
        setCossSwitchChecked(control, !enabled);
        setStatus?.(error.message, true);
      } finally {
        setDisabled(false);
      }
    },
  });

  setDisabled(true);
  getYoutubeWatchPlaylistEnabled()
    .then((enabled) => {
      setCossSwitchChecked(control, enabled);
      setDisabled(false);
    })
    .catch((error) => setStatus?.(error.message, true));

  panel.append(field);
  return panel;
}
