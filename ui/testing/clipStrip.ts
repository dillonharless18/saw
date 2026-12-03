import { act, fireEvent, screen, within } from "@testing-library/react";

const IN_THE_STRIP_Y = 30;

const theStrip = () => screen.getByRole("list", { name: "Clips" });

export const blocksInTheStrip = () => within(theStrip()).queryAllByRole("listitem");

export const blockNamed = (name: string) => within(theStrip()).getByRole("listitem", { name: new RegExp(`^${name},`) });

export async function pressBlock(name: string) {
  await act(async () => {
    fireEvent.mouseDown(blockNamed(name), { button: 0 });
    fireEvent.mouseUp(blockNamed(name), { button: 0 });
  });
}

export async function pressInTheStrip(target: Element, clientX: number) {
  await act(async () => {
    fireEvent.mouseDown(target, { button: 0, clientX, clientY: IN_THE_STRIP_Y });
  });
}

export async function moveThePointerTo(clientX: number) {
  await act(async () => {
    fireEvent.mouseMove(window, { clientX, clientY: IN_THE_STRIP_Y });
  });
}

export async function letGoAt(clientX: number) {
  await act(async () => {
    fireEvent.mouseUp(window, { button: 0, clientX, clientY: IN_THE_STRIP_Y });
  });
}

export async function dragInTheStrip(target: Element, fromX: number, toX: number) {
  await pressInTheStrip(target, fromX);
  await moveThePointerTo(toX);
  await letGoAt(toX);
}
