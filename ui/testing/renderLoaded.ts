import { act, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";

export async function renderLoaded(app: ReactElement): Promise<HTMLElement> {
  await act(async () => {
    render(app);
  });
  return screen.getByLabelText("Piano roll");
}
