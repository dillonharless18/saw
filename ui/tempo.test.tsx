// Seam: the tempo, set by hand in the header, through the UI.
// The bridge is faked at the IPC boundary; `respond` plays the Rust core.

import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp() {
  const bridge = createFakeBridge(project); // 120 bpm
  bridge.respond = (command) => ({
    project: command.type === "setTempo" ? { ...project, tempoBpm: command.bpm } : project,
    notes: [],
  });
  await renderLoaded(<App bridge={bridge} />);
  const tempo = screen.getByLabelText("Tempo") as HTMLInputElement;
  return { bridge, tempo, user: userEvent.setup() };
}

describe("the Tempo field", () => {
  it("shows the project's tempo", async () => {
    const { tempo } = await renderApp();
    expect(tempo.value).toBe("120");
  });

  it("sets the tempo on Enter and shows what the core returns", async () => {
    const { bridge, tempo, user } = await renderApp();

    await user.clear(tempo);
    await user.type(tempo, "95{Enter}");

    expect(bridge.commands).toEqual([{ type: "setTempo", bpm: 95 }]);
    expect(tempo.value).toBe("95");
    // The keyboard is handed back, so Space plays and ⌘Z undoes straight away.
    expect(document.activeElement).not.toBe(tempo);
  });

  it("takes a tempo with a fraction", async () => {
    const { bridge, tempo, user } = await renderApp();
    await user.clear(tempo);
    await user.type(tempo, "97.5{Enter}");
    expect(bridge.commands).toEqual([{ type: "setTempo", bpm: 97.5 }]);
  });

  it.each(["19", "301", "fast", "", "1e2", "-90"])("refuses %j, says what is allowed and keeps the tempo", async (typed) => {
    const { bridge, tempo, user } = await renderApp();

    await user.clear(tempo);
    if (typed) await user.type(tempo, typed);
    await user.keyboard("{Enter}");

    expect(bridge.commands).toEqual([]);
    expect(tempo.value).toBe("120");
    expect(screen.getByRole("alert").textContent).toContain("20 to 300 bpm");
  });

  it("abandons what was typed on Escape", async () => {
    const { bridge, tempo, user } = await renderApp();
    await user.clear(tempo);
    await user.type(tempo, "200{Escape}");
    expect(bridge.commands).toEqual([]);
    expect(tempo.value).toBe("120");
  });

  it("follows an undo", async () => {
    const { bridge, tempo, user } = await renderApp();
    await user.clear(tempo);
    await user.type(tempo, "95{Enter}");

    bridge.respondHistory = () => ({ project, notes: [] });
    await user.keyboard("{Meta>}z{/Meta}");

    await waitFor(() => expect(tempo.value).toBe("120"));
  });
});
