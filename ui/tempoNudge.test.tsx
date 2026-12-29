import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, onLow, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(tempoBpm = 120) {
  const bridge = createFakeBridge({ ...project, tempoBpm });
  const canvas = await renderLoaded(<App bridge={bridge} />);
  const tempo = screen.getByRole("textbox", { name: "Tempo" }) as HTMLInputElement;
  return { bridge, canvas, tempo, user: userEvent.setup() };
}

const tempos = (calls: readonly { type: string }[]) => calls.map((call) => ("bpm" in call ? call.bpm : call.type));

describe("nudging the tempo with Up and Down in the Tempo field", () => {
  it("moves it 1 bpm a press, live, as one run that ends when the field is left", async () => {
    const { bridge, tempo, user } = await renderApp();

    await user.click(tempo);
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowDown}{ArrowUp}");
    await waitFor(() => expect(tempo.value).toBe("122"));
    expect(bridge.endDragCalls).toBe(0);
    await user.tab();

    await waitFor(() => expect(bridge.endDragCalls).toBe(1));
    expect(tempos(bridge.dragCalls).at(-1)).toBe(122);
    expect(bridge.dragCalls.every((call) => call.type === "tempo")).toBe(true);
    expect(bridge.commands).toEqual([]);
  });

  it("keeps a tempo's fraction", async () => {
    const { bridge, tempo, user } = await renderApp(97.5);

    await user.click(tempo);
    await user.keyboard("{ArrowDown}");

    await waitFor(() => expect(tempo.value).toBe("96.5"));
    expect(tempos(bridge.dragCalls)).toEqual([96.5]);
  });

  it("never moves the selected notes", async () => {
    const { bridge, canvas, tempo, user } = await renderApp();
    await click(canvas, onLow);

    await user.click(tempo);
    await user.keyboard("{ArrowUp}{ArrowDown}{ArrowDown}");
    await user.tab();

    await waitFor(() => expect(bridge.endDragCalls).toBe(1));
    expect(bridge.commands).toEqual([]);
  });

  it("does not stop the music", async () => {
    const { bridge, tempo, user } = await renderApp();
    await user.keyboard(" ");
    expect(bridge.toggleCalls).toBe(1);

    await user.click(tempo);
    await user.keyboard("{ArrowUp}{Enter}");

    await waitFor(() => expect(bridge.endDragCalls).toBe(1));
    expect(bridge.toggleCalls).toBe(1);
  });

  it("still takes a typed number with Enter as one change", async () => {
    const { bridge, tempo, user } = await renderApp();

    await user.click(tempo);
    await user.clear(tempo);
    await user.keyboard("90{Enter}");

    await waitFor(() => expect(bridge.commands).toEqual([{ type: "setTempo", bpm: 90 }]));
    expect(bridge.dragCalls).toEqual([]);
  });
});
