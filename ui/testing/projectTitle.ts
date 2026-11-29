import { waitFor } from "@testing-library/react";
import { expect } from "vitest";

const EDITED = " — Edited";

export const shownName = () => document.title.replace(EDITED, "");

export const shownAsEdited = () => document.title.endsWith(EDITED);

export const untilShownAsEdited = () => waitFor(() => expect(shownAsEdited()).toBe(true));
