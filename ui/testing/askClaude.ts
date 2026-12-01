import { screen } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";

export async function askClaude(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(reply);
}

export async function askClaudeAndLeaveTheBox(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await askClaude(user, question, reply);
  (document.activeElement as HTMLElement).blur();
}
