import { act, fireEvent, screen, within } from "@testing-library/react";

export const blocksInTheStrip = () => within(screen.getByRole("list", { name: "Clips" })).queryAllByRole("listitem");

export const blockNamed = (name: string) =>
  within(screen.getByRole("list", { name: "Clips" })).getByRole("listitem", { name: new RegExp(`^${name},`) });

export async function pressBlock(name: string) {
  await act(async () => {
    fireEvent.mouseDown(blockNamed(name), { button: 0 });
    fireEvent.mouseUp(blockNamed(name), { button: 0 });
  });
}
