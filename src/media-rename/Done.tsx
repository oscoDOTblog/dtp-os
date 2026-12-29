import { useState } from "react";
import type { Applied, Batch, Shot } from "./api";
import { count } from "./format";
import FolderBar from "./FolderBar";
import Problems from "./Problems";
import ShotRow from "./ShotRow";

export default function Done({
  folder,
  shots,
  applied: { batch, problems },
  onChooseFolder,
  onUndo,
}: {
  folder: string;
  shots: Shot[];
  applied: Applied;
  onChooseFolder: () => void;
  onUndo: (batch: Batch) => Promise<void>;
}) {
  const [undoing, setUndoing] = useState(false);
  const failed = new Set(problems.map(({ name }) => name));
  const renamed = shots
    .map((shot) => ({
      ...shot,
      files: shot.files.filter(({ from }) => !failed.has(from)),
    }))
    .filter((shot) => shot.files.length > 0);

  return (
    <main className="workspace">
      <FolderBar
        folder={folder}
        disabled={undoing}
        onChooseFolder={onChooseFolder}
      />
      <div className="list">
        <Problems title="Not renamed" problems={problems} />
        <ul>
          {renamed.map((shot) => (
            <li className="row" key={shot.files[0].from}>
              <span className="renamed-dot" />
              <ShotRow shot={shot} />
            </li>
          ))}
        </ul>
      </div>
      <footer className="actions">
        <p role="status">
          Renamed {count(batch?.renames.length ?? 0, "file")}.
        </p>
        {batch && (
          <button
            disabled={undoing}
            onClick={() => {
              setUndoing(true);
              onUndo(batch);
            }}
          >
            {undoing ? "Undoing…" : "Undo"}
          </button>
        )}
      </footer>
    </main>
  );
}
