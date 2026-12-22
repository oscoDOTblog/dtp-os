import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

type PlannedRename = {
  from: string;
  to: string;
  kind: "image" | "video";
  dateSource: "metadata" | "fileName" | "modified";
};
type Plan = { renames: PlannedRename[]; alreadyNamed: number };
type Failure = { from: string; reason: string };

type State =
  | { step: "start"; error?: string }
  | { step: "scanning"; folder: string }
  | { step: "review"; folder: string; plan: Plan }
  | { step: "renaming"; folder: string; plan: Plan }
  | { step: "done"; folder: string; plan: Plan; failures: Failure[] };

const DATE_SOURCE_LABELS = {
  metadata: "Date taken",
  fileName: "Old file name",
  modified: "Modified date",
};

const files = (count: number) =>
  `${count.toLocaleString()} ${count === 1 ? "file" : "files"}`;

export default function MediaRename() {
  const [state, setState] = useState<State>({ step: "start" });

  async function chooseFolder() {
    const folder = await open({ directory: true, title: "Choose a folder" });
    if (!folder) return;
    setState({ step: "scanning", folder });
    try {
      const plan = await invoke<Plan>("plan_media_renames", { folder });
      setState({ step: "review", folder, plan });
    } catch (error) {
      setState({
        step: "start",
        error: `Couldn't read ${folder}. ${error}`,
      });
    }
  }

  async function rename(folder: string, plan: Plan) {
    setState({ step: "renaming", folder, plan });
    const renames = plan.renames.map(({ from, to }) => ({ from, to }));
    const failures = await invoke<Failure[]>("apply_media_renames", {
      folder,
      renames,
    });
    setState({ step: "done", folder, plan, failures });
  }

  if (state.step === "start") {
    return <Start error={state.error} onChoose={chooseFolder} />;
  }

  const { folder } = state;
  return (
    <main className="workspace">
      <header className="toolbar">
        <div className="folder">
          <h1>{folder.split(/[\\/]/).filter(Boolean).pop() ?? folder}</h1>
          <p>{folder}</p>
        </div>
        <button
          onClick={chooseFolder}
          disabled={state.step === "scanning" || state.step === "renaming"}
        >
          Choose another folder
        </button>
      </header>

      {state.step === "scanning" ? (
        <p className="message" role="status">
          Reading dates from your photos and videos…
        </p>
      ) : state.plan.renames.length === 0 ? (
        <NothingToRename alreadyNamed={state.plan.alreadyNamed} />
      ) : (
        <>
          <RenameList
            renames={state.plan.renames}
            failures={state.step === "done" ? state.failures : []}
          />
          <footer className="actions">
            {state.step === "done" ? (
              <Result
                total={state.plan.renames.length}
                failed={state.failures.length}
              />
            ) : (
              <>
                <Summary plan={state.plan} />
                <button
                  className="primary"
                  disabled={state.step === "renaming"}
                  onClick={() => rename(folder, state.plan)}
                >
                  {state.step === "renaming"
                    ? "Renaming…"
                    : `Rename ${files(state.plan.renames.length)}`}
                </button>
              </>
            )}
          </footer>
        </>
      )}
    </main>
  );
}

function Start({ error, onChoose }: { error?: string; onChoose: () => void }) {
  return (
    <main className="start">
      <h1>Name photos and videos by when they were taken</h1>
      <dl className="example">
        <dt>DSC_0412.JPG</dt>
        <dd>
          <NewName name="IMG_20260704_183012.JPG" kind="image" />
        </dd>
        <dt>MVI_0413.MP4</dt>
        <dd>
          <NewName name="VID_20260704_183145.MP4" kind="video" />
        </dd>
      </dl>
      <button className="primary" onClick={onChoose}>
        Choose a folder
      </button>
      <p>You'll see every new name before anything changes.</p>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </main>
  );
}

function NothingToRename({ alreadyNamed }: { alreadyNamed: number }) {
  return (
    <p className="message">
      {alreadyNamed > 0
        ? `Nothing to rename. ${files(alreadyNamed)} already named by date.`
        : "No photos or videos here. Files in subfolders aren't included, so choose the folder that holds them directly."}
    </p>
  );
}

function RenameList({
  renames,
  failures,
}: {
  renames: PlannedRename[];
  failures: Failure[];
}) {
  const reasons = new Map(failures.map(({ from, reason }) => [from, reason]));
  return (
    <div className="list">
      <div className="row columns" aria-hidden="true">
        <span>Old name</span>
        <span>New name</span>
        <span>Date from</span>
      </div>
      <ul>
        {renames.map(({ from, to, kind, dateSource }) => {
          const reason = reasons.get(from);
          return (
            <li className="row" key={from}>
              <span className="old-name" title={from}>
                {from}
              </span>
              {reason ? (
                <span className="error">Not renamed: {reason}</span>
              ) : (
                <NewName name={to} kind={kind} />
              )}
              <span className={`source ${dateSource}`}>
                {DATE_SOURCE_LABELS[dateSource]}
              </span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function NewName({ name, kind }: { name: string; kind: "image" | "video" }) {
  return (
    <span className="new-name">
      <span className={kind}>{name.slice(0, 3)}</span>
      {name.slice(3)}
    </span>
  );
}

function Summary({ plan }: { plan: Plan }) {
  const guessed = plan.renames.filter(
    ({ dateSource }) => dateSource === "modified",
  ).length;
  return (
    <div className="summary">
      {guessed > 0 && (
        <p>
          <strong>{files(guessed)}</strong> with no date taken will use the
          modified date instead, which may be wrong.
        </p>
      )}
      {plan.alreadyNamed > 0 && (
        <p>{files(plan.alreadyNamed)} already named by date.</p>
      )}
    </div>
  );
}

function Result({ total, failed }: { total: number; failed: number }) {
  return (
    <p className="summary" role="status">
      Renamed {files(total - failed)}.
      {failed > 0 && ` ${files(failed)} couldn't be renamed.`}
    </p>
  );
}
