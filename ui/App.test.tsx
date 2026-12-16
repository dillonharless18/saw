// Seam 2: the UI's keyboard-to-transport behaviour.
//
// The bridge is faked at the IPC boundary — the only fake in these tests.
// Everything inside the UI runs for real.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";

afterEach(cleanup);

describe("transport keyboard control", () => {
  it("starts playback when Space is pressed", async () => {
    const bridge = createFakeBridge();
    const user = userEvent.setup();
    await renderLoaded(<App bridge={bridge} />);

    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(1);
    expect(await screen.findByText("Playing")).toBeTruthy();
  });

  it("toggles once when Space is held down and auto-repeats", async () => {
    const bridge = createFakeBridge();
    await renderLoaded(<App bridge={bridge} />);

    // The OS sends one keydown, then repeated keydowns flagged `repeat`.
    fireEvent.keyDown(window, { code: "Space", key: " " });
    for (let i = 0; i < 5; i++) {
      fireEvent.keyDown(window, { code: "Space", key: " ", repeat: true });
    }
    fireEvent.keyUp(window, { code: "Space", key: " " });

    expect(bridge.toggleCalls).toBe(1);
    expect(await screen.findByText("Playing")).toBeTruthy();
  });

  it("toggles once per Space press even while the play button has focus", async () => {
    const bridge = createFakeBridge();
    const user = userEvent.setup();
    render(<App bridge={bridge} />);

    await user.click(screen.getByRole("button", { name: "Play" }));
    expect(await screen.findByRole("button", { name: "Stop" })).toBeTruthy();

    // The button keeps focus after the click; browsers also "click" a focused
    // button on Space, which must not cause a second toggle.
    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(2);
    expect(await screen.findByText("Stopped")).toBeTruthy();
  });

  it("lets Space type normally in a text field instead of toggling", async () => {
    const bridge = createFakeBridge();
    const user = userEvent.setup();
    render(
      <>
        <App bridge={bridge} />
        <input aria-label="chat" />
      </>,
    );

    await user.type(screen.getByLabelText("chat"), "a b");

    expect(bridge.toggleCalls).toBe(0);
    expect((screen.getByLabelText("chat") as HTMLInputElement).value).toBe("a b");
  });
});
