import { within } from "@testing-library/react";
import { expect } from "vitest";

import { token } from "./themeRules";

const FILLED = "primary";
const ACCENT = "--accent";

export const filledButtonsIn = (question: HTMLElement) => {
  expect(token(`button.${FILLED}`, "background")).toBe(ACCENT);
  return within(question)
    .getAllByRole("button")
    .filter((button) => button.classList.contains(FILLED));
};
