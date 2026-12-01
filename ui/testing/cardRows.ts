import { within } from "@testing-library/react";

export const rowsOn = (card: HTMLElement) => within(card).getAllByRole("listitem").map((row) => row.textContent);
