// What the app shows of the open project's name and whether it has unsaved
// changes, for tests to read in one place.

import { screen } from "@testing-library/react";

/** The open project's name as shown ("Untitled" until it is saved). */
export const shownName = () => screen.getByLabelText("Project name").textContent;

/** Whether the app is showing that there are unsaved changes. */
export const shownAsEdited = () => screen.queryByLabelText("Unsaved changes marker") !== null;
