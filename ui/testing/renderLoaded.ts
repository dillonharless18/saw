import { act, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";

/** Render the app, let it load its project, and hand back the piano roll. */
export async function renderLoaded(app: ReactElement) {
  render(app);
  const canvas = await screen.findByLabelText("Piano roll");
  // Let the roll render at its measured size, so presses hit a laid-out grid.
  await act(async () => {});
  return canvas;
}
