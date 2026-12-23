import { within } from "@testing-library/react";

const FILLED = "primary";

export const filledButtonsIn = (question: HTMLElement) =>
  within(question)
    .getAllByRole("button")
    .filter((button) => button.classList.contains(FILLED));
