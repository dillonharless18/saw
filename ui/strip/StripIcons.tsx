import type { ReactNode } from "react";

import type { StripEntryId } from "./stripEntries";

const drawn = (strokes: ReactNode) => (
  <svg className="side-strip-icon" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
    {strokes}
  </svg>
);

export const STRIP_ICONS: Record<StripEntryId, ReactNode> = {
  chat: drawn(<path d="M4 4.5h12a1.5 1.5 0 0 1 1.5 1.5v6.5A1.5 1.5 0 0 1 16 14H9.5L6 17v-3H4a1.5 1.5 0 0 1-1.5-1.5V6A1.5 1.5 0 0 1 4 4.5z" />),
  lyrics: drawn(<path d="M4 5.5h12M4 10h12M4 14.5h7" />),
  lens: drawn(
    <>
      <circle cx="10" cy="10" r="6.5" />
      <path d="M6.8 9.6a3.3 3.3 0 0 1 2.6-2.8" />
    </>,
  ),
  teachSounds: drawn(<path d="M2.5 10h2M6 7v6M9 4.5v11M12 7.5v5M15 6v8M17.5 9v2" />),
  settings: drawn(
    <>
      <circle cx="10" cy="10" r="2.6" />
      <circle cx="10" cy="10" r="5.6" />
      <path d="M10 2.2v2.2M10 15.6v2.2M2.2 10h2.2M15.6 10h2.2M4.5 4.5l1.55 1.55M13.95 13.95l1.55 1.55M4.5 15.5l1.55-1.55M13.95 6.05l1.55-1.55" />
    </>,
  ),
};
