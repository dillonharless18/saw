import { fireEvent, within } from "@testing-library/react";

export const rowsOn = (card: HTMLElement) =>
  within(card)
    .getAllByRole("listitem")
    .map((row) => row.querySelector(".proposal-row-counts")?.textContent ?? null);

export const summariesOn = (card: HTMLElement) =>
  within(card)
    .getAllByRole("listitem")
    .map((row) => row.querySelector(".proposal-row-summary")?.textContent ?? null);

const foldOn = (card: HTMLElement) => card.querySelector<HTMLButtonElement>(".proposal-fold");

export const headlineOn = (card: HTMLElement) => {
  const fold = foldOn(card);
  return fold ? within(fold).getByText((_, element) => element?.parentElement === fold && element.getAttribute("aria-hidden") !== "true").textContent : null;
};

export function unfold(card: HTMLElement): HTMLElement {
  const fold = foldOn(card);
  if (fold?.getAttribute("aria-expanded") === "false") fireEvent.click(fold);
  return card;
}

export const answersOn = (card: HTMLElement) =>
  within(card)
    .queryAllByRole("button")
    .filter((button) => !button.classList.contains("proposal-row-summary") && !button.classList.contains("proposal-fold"));
