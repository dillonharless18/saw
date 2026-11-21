// Seam 2: the UI's keyboard-to-transport behaviour.
//
// The transport is faked at the IPC boundary — the only fake in these tests.
// Everything inside the UI runs for real.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView, Transport } from "./transport";

const emptyProject: ProjectView = {
  tempoBpm: 120,
  ticksPerBeat: 960,
  ticksPerBar: 3_840,
  loopRange: { startTick: 0, endTick: 7_680 },
  notes: [],
};

/** A transport that records toggles instead of calling Rust. */
function createFakeTransport() {
  let playing = false;
  const fake = {
    toggleCalls: 0,
    async toggle() {
      fake.toggleCalls += 1;
      playing = !playing;
      return playing;
    },
    async getProject() {
      return emptyProject;
    },
    onPlayhead() {
      return () => {};
    },
  } satisfies Transport & { toggleCalls: number };
  return fake;
}

afterEach(cleanup);

describe("transport keyboard control", () => {
  it("starts playback when Space is pressed", async () => {
    const transport = createFakeTransport();
    const user = userEvent.setup();
    render(<App transport={transport} />);

    await user.keyboard(" ");

    expect(transport.toggleCalls).toBe(1);
    expect(await screen.findByText("Playing")).toBeTruthy();
  });

  it("toggles once when Space is held down and auto-repeats", async () => {
    const transport = createFakeTransport();
    render(<App transport={transport} />);

    // The OS sends one keydown, then repeated keydowns flagged `repeat`.
    fireEvent.keyDown(window, { code: "Space", key: " " });
    for (let i = 0; i < 5; i++) {
      fireEvent.keyDown(window, { code: "Space", key: " ", repeat: true });
    }
    fireEvent.keyUp(window, { code: "Space", key: " " });

    expect(transport.toggleCalls).toBe(1);
    expect(await screen.findByText("Playing")).toBeTruthy();
  });

  it("toggles once per Space press even while the play button has focus", async () => {
    const transport = createFakeTransport();
    const user = userEvent.setup();
    render(<App transport={transport} />);

    await user.click(screen.getByRole("button", { name: "Play" }));
    expect(await screen.findByRole("button", { name: "Stop" })).toBeTruthy();

    // The button keeps focus after the click; browsers also "click" a focused
    // button on Space, which must not cause a second toggle.
    await user.keyboard(" ");

    expect(transport.toggleCalls).toBe(2);
    expect(await screen.findByText("Stopped")).toBeTruthy();
  });

  it("lets Space type normally in a text field instead of toggling", async () => {
    const transport = createFakeTransport();
    const user = userEvent.setup();
    render(
      <>
        <App transport={transport} />
        <input aria-label="chat" />
      </>,
    );

    await user.type(screen.getByLabelText("chat"), "a b");

    expect(transport.toggleCalls).toBe(0);
    expect((screen.getByLabelText("chat") as HTMLInputElement).value).toBe("a b");
  });
});
