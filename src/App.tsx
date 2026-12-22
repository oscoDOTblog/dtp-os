import MediaRename from "./media-rename/MediaRename";
import ThemeButton from "./ThemeButton";

export default function App() {
  return (
    <>
      <header className="masthead">
        <div className="wordmark">
          <svg viewBox="0 0 28 28" aria-hidden="true">
            <path d="M14 2 26 14 14 26 2 14Z" />
            <path d="M14 2 19 14 14 26 9 14Z" />
            <path d="M2 14H26" />
          </svg>
          <p>
            <strong>dtp-os</strong>
            <span className="label">Various cool things</span>
          </p>
        </div>
        <ThemeButton />
      </header>
      <MediaRename />
    </>
  );
}
