import { screen, waitFor, within } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";
import { expect } from "vitest";

import { letTheAppRunItsEffects } from "./appEffects";

const stopButton = () => within(screen.getByRole("complementary", { name: "Chat" })).queryByRole("button", { name: "Stop" });

export async function claudeHasAnswered() {
  await waitFor(() => expect(stopButton()).toBeNull());
  await letTheAppRunItsEffects();
}

export async function askClaude(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(reply);
  await claudeHasAnswered();
}

export async function askClaudeAndLeaveTheBox(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await askClaude(user, question, reply);
  (document.activeElement as HTMLElement).blur();
}
