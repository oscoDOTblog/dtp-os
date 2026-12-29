import { invoke } from "@tauri-apps/api/core";

export type Rename = { from: string; to: string };
export type Problem = { name: string; reason: string };

/** Files that belong together, such as a Live Photo's photo and video. */
export type Shot = {
  files: Rename[];
  dateSource: "metadata" | "fileName" | "modified";
};

export type Plan = {
  shots: Shot[];
  alreadyNamed: number;
  unreadable: Problem[];
  utcVideos: number;
};

export type Batch = {
  id: number;
  folder: string;
  renamedAt: string;
  renames: Rename[];
};

export type Applied = { batch: Batch | null; problems: Problem[] };
export type Undone = { restored: number; problems: Problem[] };

/** `timeZone` is an IANA name, or `null` for this computer's time zone. */
export const planRenames = (folder: string, timeZone: string | null) =>
  invoke<Plan>("plan_media_renames", { folder, timeZone });

export const applyRenames = (folder: string, renames: Rename[]) =>
  invoke<Applied>("apply_media_renames", { folder, renames });

/** Past renames that can be undone, oldest first. */
export const listRenames = () => invoke<Batch[]>("list_media_renames");

export const undoRenames = (id: number) =>
  invoke<Undone>("undo_media_renames", { id });
