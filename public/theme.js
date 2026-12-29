// Runs before the first paint, so a saved light theme doesn't flash dark.
try {
  if (localStorage.getItem("theme") === "light") {
    document.documentElement.dataset.theme = "light";
  }
} catch {
  // Storage is unavailable, so stay on the dark theme.
}
