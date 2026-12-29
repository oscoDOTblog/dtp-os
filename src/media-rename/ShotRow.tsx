import type { Shot } from "./api";

const DATE_SOURCE_LABELS = {
  metadata: "Date taken",
  fileName: "Old file name",
  modified: "Modified date",
};

/** The columns shared by every list of shots. */
export default function ShotRow({ shot }: { shot: Shot }) {
  return (
    <>
      <span className="files">
        {shot.files.map(({ from, to }) => (
          <span className="names" key={from}>
            <span className="old-name" title={from}>
              {from}
            </span>
            <span className="new-name">{to}</span>
          </span>
        ))}
      </span>
      <span className="label">{DATE_SOURCE_LABELS[shot.dateSource]}</span>
    </>
  );
}
