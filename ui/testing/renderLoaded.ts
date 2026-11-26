import { act, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";

/**
 * Render the app, let it load its project, and hand back the piano roll.
 *
 * The roll's canvas is on the page before the roll knows its size, and until
 * then it drops presses. Waiting for the canvas with `findBy` is not enough:
 * the project arrives while `findBy` has `act` switched off, so the roll then
 * mounts and measures itself on React's scheduler, however long that takes.
 * Rendering inside one awaited `act` keeps all of it, project, mount and
 * measuring, on act's queue, and act returns once nothing is left to do.
 */
export async function renderLoaded(app: ReactElement) {
  await act(async () => {
    render(app);
  });
  return screen.getByLabelText("Piano roll");
}
