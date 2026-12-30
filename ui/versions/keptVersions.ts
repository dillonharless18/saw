import type { KeptVersion } from "../bridge";

export const KEPT_VERSIONS = "Kept Versions";

export interface VersionShown {
  readonly title: string;
  readonly kept: string;
  readonly opens: boolean;
  readonly whyNot: string | null;
}

const NOT_READ = "SAW can’t read this version. Delete it, or keep it for a newer SAW.";
const NEWER = "A newer SAW kept this version. Open it there.";

export function versionShown({ name, kept, state }: KeptVersion): VersionShown {
  switch (state) {
    case "named":
      return { title: name ?? "", kept, opens: true, whyNot: null };
    case "damaged":
      return { title: "Can’t be read", kept, opens: false, whyNot: NOT_READ };
    case "newer":
      return { title: "Made by a newer SAW", kept, opens: false, whyNot: NEWER };
  }
}

export const nothingKeptWords = (saved: boolean) =>
  saved
    ? "No versions kept yet. File ▸ Keep This Version… keeps the song as it is now under a name, and no save pushes it out."
    : "Versions are kept in the song’s folder, so they start once the song is saved.";

export const deleteAsked = (title: string) => `Delete the version “${title}”?`;
