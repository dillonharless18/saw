import { screen, within } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";

export const unsavedPrompt = () => screen.queryByRole("alertdialog", { name: "Unsaved changes" });

export async function answerUnsavedPrompt(user: ReturnType<typeof userEvent.setup>, label: "Save" | "Don't Save" | "Cancel") {
  await user.click(within(await screen.findByRole("alertdialog", { name: "Unsaved changes" })).getByRole("button", { name: label }));
}
