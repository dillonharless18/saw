// Seam: Claude changing the project's settings (length, loop, tempo), from
// prompt to tool call to the card in the chat and its Undo, through the UI.
//
// The bridge is faked at the IPC boundary (it plays the Rust core) and the
// model provider is scripted. The tool loop, the set_project tool, the chat
// panel and the header fields run for real.

import { act, cleanup, render, screen, within, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { createFakeBridge, settingsAsked } from "../testing/fakeBridge";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const settingsCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_project",
  input: { length_bars: null, loop_start_bar: null, loop_end_bar: null, tempo_bpm: null, ...input },
});
/** Claude makes the project 8 bars at 126 bpm, then says so. */
const longerAndFaster: Script[] = [
  asks(settingsCall("s1", { length_bars: 8, tempo_bpm: 126 })),
  says("It's 8 bars now, and a little faster."),
];

async function renderApp(scripts: Script[] = longerAndFaster, bridge = createFakeBridge(project) /* 2 bars at 120 bpm */) {
  const provider = createScriptedProvider(...scripts);
  render(<App bridge={bridge} createProvider={() => provider} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, provider, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(reply);
}

const card = () => screen.findByRole("group", { name: "Project changed" });
const field = (label: string) => (screen.getByLabelText(label) as HTMLInputElement).value;

describe("a change of key Claude makes", () => {
  const intoAMinor: Script[] = [asks(settingsCall("k1", { key_root: "A", key_scale: "minor" })), says("It's in A minor now.")];

  it("takes effect at once: the header shows it, and a card says so", async () => {
    const { bridge, provider, user } = await renderApp(intoAMinor);

    await ask(user, "put it in A minor", "It's in A minor now.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ key: { root: 9, scale: "minor" } })]);
    expect((screen.getByLabelText("Key") as HTMLSelectElement).selectedOptions[0].textContent).toBe("A");
    expect((screen.getByLabelText("Scale") as HTMLSelectElement).selectedOptions[0].textContent).toBe("Minor");
    // The fake core's words for the change (the real ones, "Key none → A minor", are the core's and tested there).
    expect(within(await card()).getByText("Key → root 9, minor")).toBeTruthy();
    // The tool Claude was offered names the scales the core has (the fake's three).
    const offered = provider.requests[0].tools.find((t) => t.name === "set_project")?.inputSchema as {
      properties: { key_scale: { enum: unknown[] } };
    };
    expect(offered.properties.key_scale.enum).toEqual(["major", "minor", "dorian", "unchanged"]);
  });
});

describe("Claude taking the project out of its key", () => {
  it("clears it at once, with a card, and the Scale menu goes", async () => {
    const outOfKey: Script[] = [asks(settingsCall("k2", { key_root: "none", key_scale: "unchanged" })), says("No key now.")];
    const bridge = createFakeBridge({ ...project, key: { root: 9, scale: "minor", pitchClasses: [] } });
    const { user } = await renderApp(outOfKey, bridge);
    expect(screen.queryByLabelText("Scale")).not.toBeNull();

    await ask(user, "take the key off", "No key now.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ clearKey: true })]);
    expect((screen.getByLabelText("Key") as HTMLSelectElement).selectedOptions[0].textContent).toBe("None");
    expect(screen.queryByLabelText("Scale")).toBeNull();
    expect(within(await card()).getByText("Key → none")).toBeTruthy();
  });
});

describe("a settings change Claude makes", () => {
  it("takes effect at once and shows as a card under the reply", async () => {
    const { bridge, provider, user } = await renderApp();

    await ask(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ lengthBars: 8, tempoBpm: 126 })]);
    // Claude is told what happened.
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "s1", content: "Done: Length 2 → 8 bars; Tempo 120 → 126 bpm.", isError: false }],
    });
    // The header shows the project as it now is: nothing waited to be accepted.
    expect([field("Bars"), field("Tempo")]).toEqual(["8", "126"]);
    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
    expect(bridge.writeCalls).toEqual([]);

    const shown = await card();
    expect(within(shown).getByText("Length 2 → 8 bars")).toBeTruthy();
    expect(within(shown).getByText("Tempo 120 → 126 bpm")).toBeTruthy();
    expect(shown.closest("[data-entry]")?.textContent).toContain("It's 8 bars now");
  });

  it("is undone, exactly, by the card's Undo button", async () => {
    const { bridge, user } = await renderApp();
    await ask(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([1]);
    // The header fields follow the core's answer a moment later.
    await waitFor(() => expect([field("Bars"), field("Tempo")]).toEqual(["2", "120"]));
    const shown = await card();
    expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(within(shown).getByText(/Undone/)).toBeTruthy();
  });

  it("offers Undo again once the change has been redone", async () => {
    const { bridge, user } = await renderApp();
    await ask(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");
    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    // ⇧⌘Z: the core brings step 1 back.
    bridge.respondHistory = () => ({ project: { ...project, lengthBars: 8, doneSteps: [1] }, notes: [] });
    await user.click(screen.getByLabelText("Piano roll"));
    await user.keyboard("{Meta>}{Shift>}z{/Shift}{/Meta}");

    expect(within(await card()).getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("no longer offers Undo once something else has been done since", async () => {
    const { bridge, user } = await renderApp();
    await ask(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    // A hand edit: the core's latest step is now another one.
    bridge.respond = () => ({ project: { ...project, lengthBars: 4, doneSteps: [1, 2] }, notes: [] });
    const bars = screen.getByLabelText("Bars");
    await user.clear(bars);
    await user.type(bars, "4{Enter}");

    const shown = await card();
    expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(within(shown).queryByText(/Undone/)).toBeNull();
    // The card still says what Claude did.
    expect(within(shown).getByText("Length 2 → 8 bars")).toBeTruthy();
  });

  it("shows as undone when the user undoes it themselves, and stays so once it can no longer be redone", async () => {
    const { bridge, user } = await renderApp();
    await ask(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    // ⌘Z: the core undoes step 1, which can be redone.
    bridge.respondHistory = () => ({ project: { ...project, redoStep: 1 }, notes: [] });
    await user.click(screen.getByLabelText("Piano roll"));
    await user.keyboard("{Meta>}z{/Meta}");
    expect(within(await card()).getByText(/Undone · ⇧⌘Z brings it back/)).toBeTruthy();

    // A new edit: step 1 is gone from the history for good, and the card must not look as if it stands.
    bridge.respond = () => ({ project: { ...project, lengthBars: 4, doneSteps: [2] }, notes: [] });
    const bars = screen.getByLabelText("Bars");
    await user.clear(bars);
    await user.type(bars, "4{Enter}");

    const shown = await card();
    expect(within(shown).getByText("Undone")).toBeTruthy();
    expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("gets a card for each change when Claude makes more than one", async () => {
    const { user } = await renderApp([
      asks(settingsCall("s1", { length_bars: 8 }), settingsCall("s2", { tempo_bpm: 90 })),
      says("Longer and slower."),
    ]);
    await ask(user, "longer and slower", "Longer and slower.");

    const cards = await screen.findAllByRole("group", { name: "Project changed" });
    expect(cards).toHaveLength(2);
    // Only the latest step can be undone from its card.
    expect(within(cards[0]).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(within(cards[1]).getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("comes back to Claude as an error it can correct when the core refuses", async () => {
    const scripts = [
      asks(settingsCall("s1", { tempo_bpm: 900 })),
      asks(settingsCall("s2", { tempo_bpm: 300 })),
      says("300 is as fast as it goes."),
    ];
    const { bridge, provider, user } = await renderApp(scripts);
    let refused = false;
    const settle = bridge.respondSettings;
    bridge.respondSettings = (settings) => {
      if (!refused && settings.tempoBpm === 900) {
        refused = true;
        throw "nothing was changed: the tempo must be 20 to 300 bpm";
      }
      return settle(settings);
    };

    await ask(user, "as fast as possible", "300 is as fast as it goes.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "s1", content: "nothing was changed: the tempo must be 20 to 300 bpm", isError: true }],
    });
    expect(await screen.findAllByRole("group", { name: "Project changed" })).toHaveLength(1);
    expect(field("Tempo")).toBe("300");
  });
});

describe("what Claude can do to the project", () => {
  it("is offered tools to read, to write and transform notes, to change settings and to change tracks, and none to save, open or create", async () => {
    const { provider, user } = await renderApp();
    await ask(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");
    expect(provider.requests[0].tools.map((t) => t.name)).toEqual(["read_region", "write_notes", "copy_bars", "transform_notes", "set_project", "change_track", "mix_track", "set_view", "set_notes_behind"]);
  });

  it("is offered tools that, taken together, are within what Anthropic's API will compile", async () => {
    // Anthropic compiles the schemas of every strict tool in a request together, and answers 400 past these
    // limits (the "Structured outputs" page of its docs, read 2026-11-23; on that day it refused the app's
    // tools at 28 fields that could each be a type or null). Tests cannot ask the API, so the tools the chat
    // really sends are counted here. A third limit, 24 optional fields, is kept by having none: every field of
    // every tool is required. (Only the top of each schema is looked at: none of them nests.)
    const MOST_STRICT_TOOLS = 20;
    const MOST_FIELDS_OF_MORE_THAN_ONE_TYPE = 16;
    const { provider, user } = await renderApp();
    await ask(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const schemas = provider.requests[0].tools.map(
      (tool) => tool.inputSchema as { properties: Record<string, { type?: unknown; anyOf?: unknown }>; required: string[] },
    );
    const fields = schemas.flatMap((schema) => Object.values(schema.properties));
    const ofMoreThanOneType = fields.filter((field) => Array.isArray(field.type) || field.anyOf !== undefined);
    const optional = schemas.flatMap((schema) => Object.keys(schema.properties).filter((name) => !schema.required.includes(name)));

    expect(schemas.length).toBeLessThanOrEqual(MOST_STRICT_TOOLS);
    expect(optional).toEqual([]);
    expect(ofMoreThanOneType.length).toBeLessThanOrEqual(MOST_FIELDS_OF_MORE_THAN_ONE_TYPE);
  });

  it("is told about the key: to stay in it, and that it can set it", () => {
    expect(SYSTEM_PROMPT).toContain("Keep the notes you write in the key unless the user asks for something outside it");
    expect(SYSTEM_PROMPT).toMatch(/project_context> block that the app adds: [^.]*\bkey\b/);
    // With no key set, Claude is asked for nothing new.
    expect(SYSTEM_PROMPT).not.toMatch(/work out what key/i);
  });

  it("is told what set_project does and what it cannot do", () => {
    expect(SYSTEM_PROMPT).toContain("set_project");
    expect(SYSTEM_PROMPT).toMatch(/cannot save, open or create projects/);
  });
});
