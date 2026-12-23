import { act, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";

async function rendered(app: ReactElement) {
  await act(async () => {
    render(app);
  });
}

export async function renderLoaded(app: ReactElement): Promise<HTMLElement> {
  await rendered(app);
  return screen.getByLabelText("Piano roll");
}

export async function renderLoadedOnPads(app: ReactElement): Promise<HTMLElement> {
  await rendered(app);
  return screen.getByLabelText("Step grid");
}

export async function renderLoadedInMix(app: ReactElement): Promise<HTMLElement> {
  await rendered(app);
  return screen.getByRole("region", { name: "Mixer" });
}
