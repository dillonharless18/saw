import { screen } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";

export const chatMoreButton = () => screen.getByRole("button", { name: "More" }) as HTMLButtonElement;

export async function chatMenuItem(user: UserEvent, item: string): Promise<HTMLButtonElement> {
  if (chatMoreButton().getAttribute("aria-expanded") !== "true") await user.click(chatMoreButton());
  return screen.getByRole("menuitem", { name: item }) as HTMLButtonElement;
}

export async function chooseFromChatMenu(user: UserEvent, item: string): Promise<void> {
  await user.click(await chatMenuItem(user, item));
}
