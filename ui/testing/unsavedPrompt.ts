import { screen, waitFor, within } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";
import { expect } from "vitest";

import { shownAsEdited } from "./projectTitle";

export const unsavedPrompt = () => screen.queryByRole("alertdialog", { name: "Unsaved changes" });

export async function answerDontSave(user: ReturnType<typeof userEvent.setup>) {
  await user.click(within(await screen.findByRole("alertdialog", { name: "Unsaved changes" })).getByRole("button", { name: "Don't Save" }));
}

export const untilShownAsEdited = () => waitFor(() => expect(shownAsEdited()).toBe(true));
