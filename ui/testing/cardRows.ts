import { within } from "@testing-library/react";

export const rowsOn = (card: HTMLElement) =>
  within(card)
    .getAllByRole("listitem")
    .map((row) => row.querySelector(".proposal-row-counts")?.textContent ?? null);

export const summariesOn = (card: HTMLElement) =>
  within(card)
    .getAllByRole("listitem")
    .map((row) => row.querySelector(".proposal-row-summary")?.textContent ?? null);

export const answersOn = (card: HTMLElement) =>
  within(card)
    .queryAllByRole("button")
    .filter((button) => !button.classList.contains("proposal-row-summary"));
