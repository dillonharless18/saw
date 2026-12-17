export interface Notice {
  readonly name: string;
  readonly text: string;
}

export const SHIPPED_NOTICES: Readonly<Record<string, string>> = import.meta.glob<string>("../**/LICENSE", { query: "?raw", import: "default", eager: true });

const folderOf = (path: string) => path.split("/").at(-2) ?? path;

export const noticesShown = (files: Readonly<Record<string, string>>): Notice[] =>
  Object.entries(files)
    .map(([path, text]) => ({ name: folderOf(path), text }))
    .sort((a, b) => a.name.localeCompare(b.name));

export const NOTICES_SHIPPED: readonly Notice[] = noticesShown(SHIPPED_NOTICES);
