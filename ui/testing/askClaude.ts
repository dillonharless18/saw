import { screen } from "@testing-library/react";
import type userEvent from "@testing-library/user-event";

export async function askClaude(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(reply);
}
