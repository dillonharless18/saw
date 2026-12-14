import { act, screen, within } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";

import type { ToolCall } from "../model/provider";
import { OPEN_IN_ROLL } from "../chat/ProposalCard";
import { GUTTER } from "./rollFixture";

export const WROTE = "I doubled the rhythm in bar 1.";
export const WROTE_AGAIN = "Second try.";
export const writeCall = (id: string): ToolCall => ({
  id,
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100\n1.1.480 F3 1/8 v90", summary: "A test change." },
});

export const EMPTY_SPACE = { clientX: GUTTER + 250, clientY: 230 };

export const letTheAppTakeInTheAnswer = () => act(async () => {});
const answersInTheCard = (card: HTMLElement) => within(card).queryByRole("button", { name: "Accept" }) !== null;
const openInTheRoll = (card: HTMLElement) => within(card).queryByRole("button", { name: OPEN_IN_ROLL }) !== null;
export const stillOpen = (card: HTMLElement) => answersInTheCard(card) || openInTheRoll(card);

const DISCARD_PROMPT = { name: "Discard the proposal?" } as const;

export const discardPrompt = () => screen.queryByRole("alertdialog", DISCARD_PROMPT);

export const findDiscardPrompt = () => screen.findByRole("alertdialog", DISCARD_PROMPT);

export async function answerDiscardPrompt(user: ReturnType<typeof userEvent.setup>, label: "Discard proposal" | "Cancel") {
  await user.click(within(await findDiscardPrompt()).getByRole("button", { name: label }));
}
