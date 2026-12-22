import { folderName } from "./format";

export default function FolderBar({
  folder,
  disabled,
  onChooseFolder,
}: {
  folder: string;
  disabled?: boolean;
  onChooseFolder: () => void;
}) {
  return (
    <header className="folder-bar">
      <div>
        <h1>{folderName(folder)}</h1>
        <p title={folder}>{folder}</p>
      </div>
      <button disabled={disabled} onClick={onChooseFolder}>
        Choose another folder
      </button>
    </header>
  );
}
