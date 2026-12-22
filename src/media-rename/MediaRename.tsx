import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  applyRenames,
  listRenames,
  planRenames,
  undoRenames,
  type Applied,
  type Batch,
  type Plan,
  type Problem,
  type Shot,
} from "./api";
import { count, folderName } from "./format";
import Done from "./Done";
import Review from "./Review";
import Start from "./Start";

export type Notice = {
  message: string;
  isError?: boolean;
  problems?: Problem[];
};

type State =
  | { step: "start"; notice?: Notice }
  | { step: "scanning"; folder: string }
  | {
      step: "review";
      folder: string;
      timeZone: string | null;
      plan: Plan;
      busy?: "scanning" | "renaming";
      error?: string;
    }
  | { step: "done"; folder: string; shots: Shot[]; applied: Applied };

export default function MediaRename() {
  const [state, setState] = useState<State>({ step: "start" });
  const [batches, setBatches] = useState<Batch[]>([]);

  const refreshBatches = useCallback(async () => {
    try {
      setBatches(await listRenames());
    } catch (error) {
      setState({
        step: "start",
        notice: {
          message: `Couldn't read your past renames. ${error}`,
          isError: true,
        },
      });
    }
  }, []);

  useEffect(() => {
    refreshBatches();
  }, [refreshBatches]);

  async function chooseFolder() {
    const folder = await open({ directory: true, title: "Choose a folder" });
    if (!folder) return;
    setState({ step: "scanning", folder });
    try {
      const plan = await planRenames(folder, null);
      setState({ step: "review", folder, timeZone: null, plan });
    } catch (error) {
      const message = `Couldn't read ${folder}. ${error}`;
      setState({ step: "start", notice: { message, isError: true } });
    }
  }

  async function undo(batch: Batch) {
    const name = folderName(batch.folder);
    let notice: Notice;
    try {
      const { restored, problems } = await undoRenames(batch.id);
      const message = `Restored ${count(restored, "old name")} in ${name}.`;
      notice = { message, problems };
    } catch (error) {
      notice = { message: `Couldn't undo. ${error}.`, isError: true };
    }
    await refreshBatches();
    setState({ step: "start", notice });
  }

  switch (state.step) {
    case "start":
      return (
        <Start
          notice={state.notice}
          batches={batches}
          onChoose={chooseFolder}
          onUndo={undo}
        />
      );

    case "scanning":
      return (
        <main className="message" role="status">
          <p className="label">{folderName(state.folder)}</p>
          <p>Reading dates from your photos and videos…</p>
        </main>
      );

    case "review": {
      const { folder, plan } = state;
      const changeTimeZone = async (timeZone: string | null) => {
        setState({ ...state, timeZone, busy: "scanning", error: undefined });
        try {
          const plan = await planRenames(folder, timeZone);
          setState({ step: "review", folder, timeZone, plan });
        } catch (error) {
          setState({ ...state, error: `Couldn't change it. ${error}` });
        }
      };
      const rename = async (shots: Shot[]) => {
        setState({ ...state, busy: "renaming", error: undefined });
        try {
          const renames = shots.flatMap((shot) => shot.files);
          const applied = await applyRenames(folder, renames);
          setState({ step: "done", folder, shots, applied });
          refreshBatches();
        } catch (error) {
          setState({ ...state, error: `Nothing was renamed. ${error}` });
        }
      };
      return (
        <Review
          // Starts afresh for each folder, but keeps ticks when only the time
          // zone changes.
          key={folder}
          folder={folder}
          plan={plan}
          timeZone={state.timeZone}
          busy={state.busy}
          error={state.error}
          onChooseFolder={chooseFolder}
          onTimeZone={changeTimeZone}
          onRename={rename}
        />
      );
    }

    case "done":
      return (
        <Done
          folder={state.folder}
          shots={state.shots}
          applied={state.applied}
          onChooseFolder={chooseFolder}
          onUndo={undo}
        />
      );
  }
}
