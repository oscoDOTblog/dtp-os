import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

const root = document.documentElement;

export default function ThemeButton() {
  // Set by public/theme.js before the app loads.
  const [isLight, setIsLight] = useState(root.dataset.theme === "light");

  useEffect(() => {
    const theme = isLight ? "light" : "dark";
    root.dataset.theme = theme;
    try {
      localStorage.setItem("theme", theme);
    } catch {
      // Storage is unavailable, so the choice lasts until the app is closed.
    }
    // Matches the title bar and system dialogs to the app.
    getCurrentWindow().setTheme(theme).catch(console.error);
  }, [isLight]);

  const label = `Switch to ${isLight ? "dark" : "light"} mode`;
  return (
    <button
      className="icon-button"
      aria-label={label}
      title={label}
      onClick={() => setIsLight(!isLight)}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        {isLight ? (
          <path d="M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5Z" />
        ) : (
          <>
            <circle cx="12" cy="12" r="4" />
            <path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4" />
          </>
        )}
      </svg>
    </button>
  );
}
