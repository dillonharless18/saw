import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { PAD_PITCHES } from "../model/drumPatterns/patterns";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { pressKey, project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const DRUMS = 2;
const withDrums: ProjectView = { ...project, tracks: [track(1, "Synth"), track(DRUMS, "Drums", { sound: "drums" })] };

async function renderApp() {
  const bridge = createFakeBridge(withDrums);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const showTrack = async (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name }));

const patternBox = () => screen.queryByRole("dialog", { name: "Drum pattern" });
const field = (label: string) => screen.getByLabelText(label) as HTMLInputElement | HTMLSelectElement;

describe("writing a genre's drum pattern by hand", () => {
  it("opens with B on a drum kit's track and writes the chosen pattern as one step", async () => {
    const { bridge, user } = await renderApp();
    await showTrack(user, "Drums");

    const event = await pressKey("b");

    expect(event.defaultPrevented).toBe(true);
    expect(patternBox()).not.toBeNull();
    expect(field("Pattern").value).toBe("dembow");
    expect(field("From bar").value).toBe("1");
    expect(field("To bar").value).toBe("2");
    await act(async () => {
      fireEvent.change(field("Pattern"), { target: { value: "four_on_the_floor" } });
    });
    await user.click(screen.getByRole("button", { name: "Write" }));

    expect(bridge.batches).toHaveLength(1);
    const adds = bridge.batches[0].filter((command) => command.type === "addNote");
    expect(adds).toHaveLength(2 * 14);
    expect(adds[0]).toMatchObject({ trackId: DRUMS, pitch: PAD_PITCHES.kick, startTick: 0 });
    expect(patternBox()).toBeNull();
  });

  it("says where the pattern comes from", async () => {
    const { user } = await renderApp();
    await showTrack(user, "Drums");
    await pressKey("b");

    expect(patternBox()?.textContent).toContain("Future Music's reggaeton lesson");
  });

  it("does nothing on a track of pitches", async () => {
    const { bridge, user } = await renderApp();
    await showTrack(user, "Synth");

    await pressKey("b");

    expect(patternBox()).toBeNull();
    expect(bridge.batches).toEqual([]);
  });

  it("closes with Escape and writes nothing", async () => {
    const { bridge, user } = await renderApp();
    await showTrack(user, "Drums");
    await pressKey("b");

    await act(async () => {
      fireEvent.keyDown(field("Pattern"), { key: "Escape" });
    });

    expect(patternBox()).toBeNull();
    expect(bridge.batches).toEqual([]);
  });

  it("writes nothing for bars that aren't a range, and says so in the box", async () => {
    const { bridge, user } = await renderApp();
    await showTrack(user, "Drums");
    await pressKey("b");

    await act(async () => {
      fireEvent.change(field("From bar"), { target: { value: "2" } });
      fireEvent.change(field("To bar"), { target: { value: "1" } });
    });

    expect((screen.getByRole("button", { name: "Write" }) as HTMLButtonElement).disabled).toBe(true);
    expect(patternBox()?.textContent).toContain("bars 1 to 2");
    expect(bridge.batches).toEqual([]);
  });
});
