import { screen, within } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";

const DISCARD_PROMPT = { name: "Discard the proposal?" } as const;

export const discardPrompt = () => screen.queryByRole("alertdialog", DISCARD_PROMPT);

export const findDiscardPrompt = () => screen.findByRole("alertdialog", DISCARD_PROMPT);

export async function answerDiscardPrompt(user: ReturnType<typeof userEvent.setup>, label: "Discard proposal" | "Cancel") {
  await user.click(within(await findDiscardPrompt()).getByRole("button", { name: label }));
}
