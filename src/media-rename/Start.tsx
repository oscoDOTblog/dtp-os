import { useState } from "react";
import type { Batch } from "./api";
import { count, folderName } from "./format";
import type { Notice } from "./MediaRename";
import Problems from "./Problems";

const renamedAt = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
});

export default function Start({
  notice,
  batches,
  onChoose,
  onUndo,
}: {
  notice?: Notice;
  batches: Batch[];
  onChoose: () => void;
  onUndo: (batch: Batch) => Promise<void>;
}) {
  return (
    <main className="start">
      {notice && (
        <div
          className={notice.isError ? "notice error" : "notice"}
          role={notice.isError ? "alert" : "status"}
        >
          <p>{notice.message}</p>
          <Problems title="Not restored" problems={notice.problems ?? []} />
        </div>
      )}

      <section className="hero">
        <p className="label eyebrow">Photos and videos</p>
        <h1>
          Rename by date<span className="accent">.</span>
        </h1>
        <p>
          Name every photo and video after the moment it was taken. You'll see
          the new names before anything changes.
        </p>
        <button className="primary" onClick={onChoose}>
          Choose a folder
        </button>
      </section>

      {batches.length > 0 ? (
        <RecentRenames batches={batches} onUndo={onUndo} />
      ) : (
        <Example />
      )}
    </main>
  );
}

function Example() {
  return (
    <section className="panel">
      <h2 className="label">Example</h2>
      <dl className="example">
        <dt>DSC_0412.JPG</dt>
        <dd>20260704_183012.JPG</dd>
        <dt>MVI_0413.MP4</dt>
        <dd>20260704_183145.MP4</dd>
      </dl>
    </section>
  );
}

function RecentRenames({
  batches,
  onUndo,
}: {
  batches: Batch[];
  onUndo: (batch: Batch) => Promise<void>;
}) {
  const [undoing, setUndoing] = useState<number>();
  return (
    <section className="panel">
      <h2 className="label">Recent renames</h2>
      <ul className="recent">
        {[...batches].reverse().map((batch) => (
          <li key={batch.id}>
            <div>
              <h3 title={batch.folder}>{folderName(batch.folder)}</h3>
              <p className="label">
                {count(batch.renames.length, "file")},{" "}
                {renamedAt.format(new Date(batch.renamedAt))}
              </p>
            </div>
            <button
              disabled={undoing !== undefined}
              aria-label={`Undo renaming ${folderName(batch.folder)}`}
              onClick={async () => {
                setUndoing(batch.id);
                await onUndo(batch);
                setUndoing(undefined);
              }}
            >
              {undoing === batch.id ? "Undoing…" : "Undo"}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
