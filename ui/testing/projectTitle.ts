// What the app shows of the open project's name and whether it has unsaved
// changes, for tests to read in one place. Both are in the title: the
// window's, which the page's own title follows.

import { waitFor } from "@testing-library/react";
import { expect } from "vitest";

const EDITED = " — Edited";

/** The open project's name as the title shows it ("Untitled" until it is saved). */
export const shownName = () => document.title.replace(EDITED, "");

/** Whether the title says there are unsaved changes. */
export const shownAsEdited = () => document.title.endsWith(EDITED);

export const untilShownAsEdited = () => waitFor(() => expect(shownAsEdited()).toBe(true));
