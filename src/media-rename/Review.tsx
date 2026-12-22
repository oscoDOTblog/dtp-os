import { useEffect, useRef, useState } from "react";
import type { Plan, Shot } from "./api";
import { count } from "./format";
import FolderBar from "./FolderBar";
import Problems from "./Problems";
import ShotRow from "./ShotRow";
import TimeZonePicker from "./TimeZonePicker";

const keyOf = (shot: Shot) => shot.files[0].from;

export default function Review({
  folder,
  plan,
  timeZone,
  busy,
  error,
  onChooseFolder,
  onTimeZone,
  onRename,
}: {
  folder: string;
  plan: Plan;
  timeZone: string | null;
  busy?: "scanning" | "renaming";
  error?: string;
  onChooseFolder: () => void;
  onTimeZone: (timeZone: string | null) => void;
  onRename: (shots: Shot[]) => void;
}) {
  // Only what the user changed. Everything else follows the default: ticked,
  // unless the date is a guess.
  const [choices, setChoices] = useState<ReadonlyMap<string, boolean>>(
    new Map(),
  );
  const isTicked = (shot: Shot) =>
    choices.get(keyOf(shot)) ?? shot.dateSource !== "modified";
  const ticked = plan.shots.filter(isTicked);
  const fileCount = ticked.flatMap((shot) => shot.files).length;

  if (plan.shots.length === 0) {
    return (
      <main className="workspace">
        <FolderBar folder={folder} onChooseFolder={onChooseFolder} />
        <div className="message">
          <p>
            {plan.alreadyNamed > 0
              ? `Nothing to rename. ${count(plan.alreadyNamed, "file")} already named by date.`
              : "No photos or videos to rename here. Files in subfolders aren't included, so choose the folder that holds them directly."}
          </p>
          <Problems title="Couldn't be read" problems={plan.unreadable} />
        </div>
      </main>
    );
  }

  return (
    <main className="workspace">
      <FolderBar
        folder={folder}
        disabled={busy !== undefined}
        onChooseFolder={onChooseFolder}
      />

      {plan.utcVideos > 0 && (
        <TimeZonePicker
          videos={plan.utcVideos}
          value={timeZone}
          disabled={busy !== undefined}
          onChange={onTimeZone}
        />
      )}

      <div className="list" aria-busy={busy !== undefined}>
        <div className="row columns label">
          <TickAll
            ticked={ticked.length}
            total={plan.shots.length}
            disabled={busy !== undefined}
            onChange={(checked) =>
              setChoices(new Map(plan.shots.map((s) => [keyOf(s), checked])))
            }
          />
          <div className="names">
            <span>Old name</span>
            <span>New name</span>
          </div>
          <span>Date from</span>
        </div>
        <ul>
          {plan.shots.map((shot) => {
            const key = keyOf(shot);
            const checked = isTicked(shot);
            return (
              <li key={key}>
                <label className={checked ? "row" : "row unticked"}>
                  <input
                    type="checkbox"
                    checked={checked}
                    disabled={busy !== undefined}
                    onChange={() =>
                      setChoices(new Map(choices).set(key, !checked))
                    }
                  />
                  <ShotRow shot={shot} />
                </label>
              </li>
            );
          })}
        </ul>
        <Problems title="Couldn't be read" problems={plan.unreadable} />
      </div>

      <footer className="actions">
        <div>
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          {plan.shots.some((shot) => shot.dateSource === "modified") && (
            <p>
              Check modified dates before ticking them. They're often the day a
              file was copied or downloaded.
            </p>
          )}
          {plan.alreadyNamed > 0 && (
            <p>{count(plan.alreadyNamed, "file")} already named by date.</p>
          )}
        </div>
        <button
          className="primary"
          disabled={busy !== undefined || fileCount === 0}
          onClick={() => onRename(ticked)}
        >
          {busy === "renaming"
            ? "Renaming…"
            : `Rename ${count(fileCount, "file")}`}
        </button>
      </footer>
    </main>
  );
}

function TickAll({
  ticked,
  total,
  disabled,
  onChange,
}: {
  ticked: number;
  total: number;
  disabled: boolean;
  onChange: (checked: boolean) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const isMixed = ticked > 0 && ticked < total;
  useEffect(() => {
    input.current!.indeterminate = isMixed;
  }, [isMixed]);
  return (
    <input
      ref={input}
      type="checkbox"
      aria-label="Tick all files"
      checked={ticked === total}
      disabled={disabled}
      onChange={() => onChange(ticked < total)}
    />
  );
}
