export const count = (n: number, noun: string) =>
  `${n.toLocaleString()} ${noun}${n === 1 ? "" : "s"}`;

export const folderName = (path: string) =>
  path.split(/[\\/]/).filter(Boolean).pop() ?? path;
