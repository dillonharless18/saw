import { cleanup, screen, within, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { toolParam } from "../model/claudeProvider";
import type { ToolCall, ToolSpec } from "../model/provider";
import { CLAUDE_PROFILE } from "../model/providerProfile";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge, emptyProject, settingsAsked } from "../testing/fakeBridge";
import { comesBefore } from "../testing/comesBefore";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, stalls, toolNamesOffered, TOOLS_OFFERED_IN_ORDER, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const settingsCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_project",
  input: { length_bars: null, cycle_start_bar: null, cycle_end_bar: null, tempo_bpm: null, ...input },
});
const longerAndFaster: Script[] = [
  asks(settingsCall("s1", { length_bars: 8, tempo_bpm: 126 })),
  says("It's 8 bars now, and a little faster."),
];

async function renderApp(scripts: Script[] = longerAndFaster, bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

type OfferedSchema = { properties: Record<string, { type?: unknown; anyOf?: unknown }>; required: string[] };
type SentTool = { name: string; strict?: boolean; input_schema: OfferedSchema };

const withoutDescriptions = (schema: Record<string, unknown>): Record<string, unknown> =>
  Object.fromEntries(
    Object.entries(schema)
      .filter(([key]) => key !== "description")
      .map(([key, value]) =>
        key === "properties"
          ? [key, Object.fromEntries(Object.entries(value as Record<string, Record<string, unknown>>).map(([name, field]) => [name, withoutDescriptions(field)]))]
          : [key, value],
      ),
  );

function whatTheApiCounts(tools: readonly ToolSpec[]) {
  const sent = tools.map((tool) => toolParam(tool, CLAUDE_PROFILE) as SentTool);
  const strict = sent.filter((tool) => tool.strict === true);
  const strictFields = strict.flatMap((tool) => Object.values(tool.input_schema.properties));
  return {
    strictTools: strict.map((tool) => tool.name),
    optional: sent.flatMap(({ input_schema: schema }) => Object.keys(schema.properties).filter((name) => !schema.required.includes(name))),
    ofMoreThanOneType: strictFields.filter((field) => Array.isArray(field.type) || field.anyOf !== undefined).length,
    grammarCharacters: strict.reduce((sum, tool) => sum + JSON.stringify(withoutDescriptions(tool.input_schema)).length, 0),
  };
}

const THE_CORES_SCALES = ["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "major-pentatonic", "minor-pentatonic"];

const card = () => screen.findByRole("group", { name: "Project changed" });
const field = (label: string) => (screen.getByLabelText(label) as HTMLInputElement).value;
const shownIn = (menu: string) => (screen.getByLabelText(menu) as HTMLSelectElement).selectedOptions[0].textContent;

describe("a change of key Claude makes", () => {
  const intoAMinor: Script[] = [asks(settingsCall("k1", { key_root: "A", key_scale: "minor" })), says("It's in A minor now.")];

  it("takes effect at once: the header shows it, and a card says so", async () => {
    const { bridge, provider, user } = await renderApp(intoAMinor);

    await askClaude(user, "put it in A minor", "It's in A minor now.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ key: { root: 9, scale: "minor" } })]);
    expect(shownIn("Key")).toBe("A");
    expect(shownIn("Scale")).toBe("Minor");
    expect(within(await card()).getByText("Key → root 9, minor")).toBeTruthy();
    const offered = offeredTool(provider.requests[0], "set_project").inputSchema as {
      properties: { key_scale: { type: string; enum?: unknown[]; description: string } };
    };
    expect(offered.properties.key_scale.enum).toBeUndefined();
    expect(offered.properties.key_scale.description).toContain("One of: major (Major), minor (Minor), dorian (Dorian).");
  });
});

describe("a piece Claude writes from scratch in a key", () => {
  const SONG = "1.1.000 D3 1/2 v90\n1.3.000 F3 1/2 v90";
  const writeCall = (summary: string): ToolCall => ({
    id: "w1",
    name: "write_notes",
    input: { track: "Synth", start_bar: 1, end_bar: 1, notes: SONG, summary },
  });
  const intoDMinorThenTheSong: Script[] = [
    asks(settingsCall("k1", { key_root: "D", key_scale: "minor" })),
    asks(writeCall("A song in D minor.")),
    says("I set the key to D minor and proposed a song in it."),
  ];

  it("in an empty project with no key, sets the key before proposing the notes, and the reply names it", async () => {
    const { bridge, provider, user } = await renderApp(intoDMinorThenTheSong, createFakeBridge(emptyProject));

    await askClaude(user, "write a song in D minor", "I set the key to D minor and proposed a song in it.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ key: { root: 2, scale: "minor" } })]);
    expect(provider.requests[1].messages.at(-1)).toMatchObject({ role: "toolResults", results: [{ callId: "k1", isError: false }] });
    expect(provider.requests[2].messages.at(-1)).toMatchObject({ role: "toolResults", results: [{ callId: "w1", isError: false }] });
    expect(bridge.writeCalls.map((write) => write.notes)).toEqual([SONG]);
    expect([shownIn("Key"), shownIn("Scale")]).toEqual(["D", "Minor"]);
    expect(within(await card()).getByText("Key → root 2, minor")).toBeTruthy();
    expect(await screen.findByRole("group", { name: "Proposed change" })).toBeTruthy();
  });

  it("keeps the key when the user rejects the notes", async () => {
    const { user } = await renderApp(intoDMinorThenTheSong, createFakeBridge(emptyProject));
    await askClaude(user, "write a song in D minor", "I set the key to D minor and proposed a song in it.");

    const proposal = await screen.findByRole("group", { name: "Proposed change" });
    await user.click(within(proposalBar()).getByRole("button", { name: "Reject" }));

    expect(await within(proposal).findByText("Set aside · Rejected")).toBeTruthy();
    expect([shownIn("Key"), shownIn("Scale")]).toEqual(["D", "Minor"]);
    expect(within(await card()).getByRole("button", { name: /Undo/ })).toBeTruthy();
  });

  it("sends no key change when the project already has pitched notes, and its key stays", async () => {
    const aNewPart: Script[] = [asks(writeCall("A new part.")), says("I proposed a new part.")];
    const inGMajor = createFakeBridge({ ...project, key: { root: 7, scale: "major", pitchClasses: [] } });
    const { bridge, user } = await renderApp(aNewPart, inGMajor);

    await askClaude(user, "write a new part in D minor for this", "I proposed a new part.");

    expect(bridge.settingsCalls).toEqual([]);
    expect(bridge.writeCalls).toHaveLength(1);
    expect([shownIn("Key"), shownIn("Scale")]).toEqual(["G", "Major"]);
  });

  it("is told to set the key of a piece it writes from scratch, and to change an existing key on a project with notes only when asked", () => {
    expect(SYSTEM_PROMPT).toContain("When you write music from scratch, in a project with no pitched notes yet, in a definite key");
    expect(SYSTEM_PROMPT).toContain("Drums alone have no key, so set none for them.");
    expect(SYSTEM_PROMPT).toContain("If no key is set, set the one you write in.");
    expect(SYSTEM_PROMPT).toContain("If a key is set and the user names a different one for the new piece, switch to it; otherwise write in the key that is set.");
    expect(SYSTEM_PROMPT).toContain("before you propose the notes, in one set_project call with any length or tempo the request needs");
    expect(SYSTEM_PROMPT).toContain("rejecting the notes leaves the key as it is, with its own card and Undo");
    expect(SYSTEM_PROMPT).toContain("Once the project has pitched notes, keep its key: change or clear it only when the user asks you to.");
    expect(SYSTEM_PROMPT).not.toContain("Set or clear the key with set_project only when the user asks you to.");
    expect(SYSTEM_PROMPT).toContain("So do it when the user asks, or when you set the key of a piece you write from scratch (below)");
  });
});

describe("Claude turning the cycle off", () => {
  it("turns it off at once, with a card, and the Cycle button shows it off", async () => {
    const cycleOff: Script[] = [asks(settingsCall("c1", { cycle: "off" })), says("The cycle is off now.")];
    const { bridge, provider, user } = await renderApp(cycleOff);
    expect(screen.getByRole("button", { name: "Cycle" }).getAttribute("aria-pressed")).toBe("true");

    await askClaude(user, "turn the cycle off", "The cycle is off now.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ cycleOn: false })]);
    expect(within(await card()).getByText("Cycle on → off")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Cycle" }).getAttribute("aria-pressed")).toBe("false");
    const offered = offeredTool(provider.requests[0], "set_project").inputSchema as { properties: { cycle: { type: unknown; enum: unknown[] } } };
    expect(offered.properties.cycle).toMatchObject({ type: "string", enum: ["on", "off", "unchanged"] });
  });
});

describe("Claude taking the project out of its key", () => {
  it("clears it at once, with a card, and the Scale menu goes", async () => {
    const outOfKey: Script[] = [asks(settingsCall("k2", { key_root: "none", key_scale: "unchanged" })), says("No key now.")];
    const bridge = createFakeBridge({ ...project, key: { root: 9, scale: "minor", pitchClasses: [] } });
    const { user } = await renderApp(outOfKey, bridge);
    expect(screen.queryByLabelText("Scale")).not.toBeNull();

    await askClaude(user, "take the key off", "No key now.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ clearKey: true })]);
    expect(shownIn("Key")).toBe("None");
    expect(screen.queryByLabelText("Scale")).toBeNull();
    expect(within(await card()).getByText("Key → none")).toBeTruthy();
  });
});

describe("a settings change Claude makes", () => {
  it("takes effect at once and shows as a card under the reply", async () => {
    const { bridge, provider, user } = await renderApp();

    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ lengthBars: 8, tempoBpm: 126 })]);
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "s1", content: "Done: Length 2 → 8 bars; Tempo 120 → 126 bpm.", isError: false }],
    });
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
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([1]);
    await waitFor(() => expect([field("Bars"), field("Tempo")]).toEqual(["2", "120"]));
    const shown = await card();
    expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(within(shown).getByText(/Undone/)).toBeTruthy();
  });

  it("offers Undo again once the change has been redone", async () => {
    const { bridge, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");
    await user.click(within(await card()).getByRole("button", { name: "Undo" }));
    await within(await card()).findByText(/Undone/);

    bridge.respondHistory = () => ({ project: { ...project, lengthBars: 8, doneSteps: [1] }, notes: [] });
    await user.click(screen.getByLabelText("Piano roll"));
    await user.keyboard("{Meta>}{Shift>}z{/Shift}{/Meta}");

    expect(await within(await card()).findByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("no longer offers Undo once something else has been done since", async () => {
    const { bridge, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    bridge.respond = () => ({ project: { ...project, lengthBars: 4, doneSteps: [1, 2] }, notes: [] });
    const bars = screen.getByLabelText("Bars");
    await user.clear(bars);
    await user.type(bars, "4{Enter}");

    const shown = await card();
    await waitFor(() => expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull());
    expect(within(shown).queryByText(/Undone/)).toBeNull();
    expect(within(shown).getByText("Length 2 → 8 bars")).toBeTruthy();
  });

  it("shows as undone when the user undoes it themselves, and stays so once it can no longer be redone", async () => {
    const { bridge, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    bridge.respondHistory = () => ({ project: { ...project, redoStep: 1 }, notes: [] });
    await user.click(screen.getByLabelText("Piano roll"));
    await user.keyboard("{Meta>}z{/Meta}");
    expect(await within(await card()).findByText(/Undone · ⇧⌘Z brings it back/)).toBeTruthy();

    bridge.respond = () => ({ project: { ...project, lengthBars: 4, doneSteps: [2] }, notes: [] });
    const bars = screen.getByLabelText("Bars");
    await user.clear(bars);
    await user.type(bars, "4{Enter}");

    const shown = await card();
    await waitFor(() => expect(within(shown).getByText("Undone")).toBeTruthy());
    expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("gets one card listing each change when Claude makes more than one, with Undo by the newest", async () => {
    const { user } = await renderApp([
      asks(settingsCall("s1", { length_bars: 8 }), settingsCall("s2", { tempo_bpm: 90 })),
      says("Longer and slower."),
    ]);
    await askClaude(user, "longer and slower", "Longer and slower.");

    const [shown, ...more] = await screen.findAllByRole("group", { name: "Project changed" });
    expect(more).toEqual([]);
    const [longer, slower] = within(shown).getAllByRole("list");
    expect(longer.textContent).toBe("Length 2 → 8 bars");
    expect(slower.textContent).toBe("Tempo 120 → 90 bpm");
    expect(within(shown).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
    expect(comesBefore(slower, within(shown).getByRole("button", { name: "Undo" }))).toBe(true);
  });

  it("shows one card listing each change while Claude is still answering", async () => {
    const { user } = await renderApp([
      asks(settingsCall("s1", { length_bars: 8 }), settingsCall("s2", { tempo_bpm: 90 })),
      stalls("Longer, and now slower"),
    ]);
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("longer and slower{Enter}");
    await screen.findByText("Longer, and now slower");

    const [shown, ...more] = screen.getAllByRole("group", { name: "Project changed" });
    expect(more).toEqual([]);
    expect(within(shown).getAllByRole("list").map((change) => change.textContent)).toEqual(["Length 2 → 8 bars", "Tempo 120 → 90 bpm"]);
    expect(within(shown).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
  });

  it("undoes the newest change in a card of several, keeping the others", async () => {
    const { bridge, user } = await renderApp([
      asks(settingsCall("s1", { length_bars: 8 }), settingsCall("s2", { tempo_bpm: 90 })),
      says("Longer and slower."),
    ]);
    await askClaude(user, "longer and slower", "Longer and slower.");
    const undoesOnlyTheNewest = bridge.respondStepUndo;
    bridge.respondStepUndo = (step) => {
      const undone = undoesOnlyTheNewest(step);
      return { ...undone, project: { ...undone.project, doneSteps: [1] } };
    };
    const shown = await card();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([2]);
    const after = await card();
    const [longer, slower] = within(after).getAllByRole("list");
    expect(longer.classList.contains("is-undone")).toBe(false);
    await waitFor(() => expect(slower.classList.contains("is-undone")).toBe(true));
    expect(comesBefore(slower, await within(after).findByText("Undone · ⇧⌘Z brings it back"))).toBe(true);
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

    await askClaude(user, "as fast as possible", "300 is as fast as it goes.");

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
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");
    expect(toolNamesOffered(provider.requests[0])).toEqual(TOOLS_OFFERED_IN_ORDER);
  });

  it("is told it cannot change its own model or effort, and where the user picks them", () => {
    expect(SYSTEM_PROMPT).toContain(
      "You cannot change which Claude model answers or how hard it thinks: the user picks the model (Opus 5.6, Opus 5.5, Sonnet 5.6, Sonnet 5.5 or Haiku 5.5) and the effort (low, medium or high) in Settings ▸ Claude, so if they ask, tell them where.",
    );
    expect(TOOLS_OFFERED_IN_ORDER.join(" ")).not.toMatch(/brain|model|effort/);
  });

  it("is told small jobs go to Haiku 5.5 while the user's switch is on, and that it cannot change the switch", () => {
    expect(SYSTEM_PROMPT).toContain("Small jobs, looking up a word's stress or summarising an earlier part of the chat, go to Claude Haiku 5.5 at low effort");
    expect(SYSTEM_PROMPT).toContain("Cheaper Model for Small Jobs switch in Settings ▸ Claude");
    expect(SYSTEM_PROMPT).toContain("you cannot change that switch either.");
    expect(TOOLS_OFFERED_IN_ORDER.join(" ")).not.toMatch(/small_jobs|cheaper/);
  });

  it("is offered tools that, taken together, are within what Anthropic's API will compile", async () => {
    const MOST_STRICT_TOOLS = 20;
    const MOST_FIELDS_OF_MORE_THAN_ONE_TYPE = 16;
    const MOST_STRICT_GRAMMAR_CHARACTERS = 3_000;
    const bridge = createFakeBridge(project);
    bridge.scales = async () => THE_CORES_SCALES.map((id) => ({ id, name: id }));
    const { provider, user } = await renderApp(longerAndFaster, bridge);
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const offered = whatTheApiCounts(provider.requests[0].tools);

    expect(provider.requests[0].tools.map((tool) => tool.name)).toContain("set_aside_proposals");
    expect(provider.requests[0].tools).toHaveLength(TOOLS_OFFERED_IN_ORDER.length);
    expect(offered.strictTools.length).toBeLessThanOrEqual(MOST_STRICT_TOOLS);
    expect(offered.optional).toEqual([]);
    expect(offered.ofMoreThanOneType).toBeLessThanOrEqual(MOST_FIELDS_OF_MORE_THAN_ONE_TYPE);
    expect(offered.grammarCharacters).toBeLessThanOrEqual(MOST_STRICT_GRAMMAR_CHARACTERS);
  });

  it("is offered remember, while the user lets Claude remember, with the tools still within what Anthropic's API will compile", async () => {
    const bridge = createFakeBridge(project);
    bridge.remembering = true;
    const { provider, user } = await renderApp(longerAndFaster, bridge);
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const offered = whatTheApiCounts(provider.requests[0].tools);

    expect(provider.requests[0].tools.map((tool) => tool.name)).toEqual([...TOOLS_OFFERED_IN_ORDER, "remember"]);
    expect(offered.strictTools.length).toBeLessThanOrEqual(20);
    expect(offered.strictTools).not.toContain("remember");
    expect(offered.optional).toEqual([]);
    expect(offered.ofMoreThanOneType).toBeLessThanOrEqual(16);
    expect(offered.grammarCharacters).toBeLessThanOrEqual(3_000);
  });

  it("is offered strict tools whose schemas use only JSON Schema's own keywords, which Claude 5.6 requires", async () => {
    const JSON_SCHEMA_KEYWORDS = new Set([
      "type", "properties", "required", "additionalProperties", "items", "enum", "const", "anyOf", "allOf",
      "$ref", "$defs", "definitions", "default", "format", "pattern", "minItems", "minLength", "maxLength", "description", "title",
    ]);
    const bridge = createFakeBridge(project);
    bridge.remembering = true;
    const { provider, user } = await renderApp(longerAndFaster, bridge);
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");
    const keywordsIn = (schema: unknown): string[] => {
      if (typeof schema !== "object" || schema === null) return [];
      const node = schema as Record<string, unknown>;
      const named = (field: string) => Object.values((node[field] ?? {}) as Record<string, unknown>);
      const listed = (field: string) => (Array.isArray(node[field]) ? (node[field] as unknown[]) : []);
      const below = [...named("properties"), ...named("$defs"), ...named("definitions"), node.items, ...listed("anyOf"), ...listed("allOf")];
      return [...Object.keys(node), ...below.flatMap(keywordsIn)];
    };

    const strict = provider.requests[0].tools.filter((tool) => tool.strict);
    const unknown = strict.flatMap((tool) => keywordsIn(tool.inputSchema).filter((keyword) => !JSON_SCHEMA_KEYWORDS.has(keyword)).map((keyword) => `${tool.name}: ${keyword}`));

    expect(strict.length).toBeGreaterThan(0);
    expect(unknown).toEqual([]);
  });

  it("is offered change_track with one more field for the glide time, amount, of one type and in use by set_glide alone", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const changeTrack = provider.requests[0].tools.find((tool) => tool.name === "change_track");
    const { properties, required } = changeTrack?.inputSchema as { properties: Record<string, { type: unknown }>; required: string[] };
    expect(Object.keys(properties)).toEqual(["operation", "track", "name", "sound", "amount", "setting", "points", "plugin", "sound_settings", "controls"]);
    expect(required).toEqual(Object.keys(properties));
    expect(properties.amount.type).toBe("integer");
  });

  it("is offered set_curve as one more change_track operation, with a setting and a list of points, each of one type and required", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const changeTrack = provider.requests[0].tools.find((tool) => tool.name === "change_track");
    const { properties, required } = changeTrack?.inputSchema as {
      properties: Record<string, { type: unknown; enum?: string[]; items?: { required: string[] } }>;
      required: string[];
    };
    expect(provider.requests[0].tools.map((tool) => tool.name)).toEqual(TOOLS_OFFERED_IN_ORDER);
    expect(properties.operation.enum).toContain("set_curve");
    expect(properties.setting).toMatchObject({ type: "string", enum: ["volume", "pan", "master_volume", "send", "control", "none"] });
    expect(properties.points).toMatchObject({ type: "array", items: { required: ["at", "value", "bend"] } });
    expect(required).toEqual(Object.keys(properties));
  });

  it("is offered set_project with one more field for the master volume, of one type and required, and no new tool", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const setProject = provider.requests[0].tools.find((tool) => tool.name === "set_project");
    const { properties, required } = setProject?.inputSchema as { properties: Record<string, { type: unknown }>; required: string[] };
    expect(Object.keys(properties)).toContain("master_volume");
    expect(properties.master_volume.type).toBe("integer");
    expect(required).toEqual(Object.keys(properties));
    expect(provider.requests[0].tools.map((tool) => tool.name)).toEqual(TOOLS_OFFERED_IN_ORDER);
  });

  it("is offered set_project with no field for the reverb, every field required, and no new tool", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const tools = provider.requests[0].tools;
    const setProject = tools.find((tool) => tool.name === "set_project");
    const { properties, required } = setProject?.inputSchema as { properties: Record<string, { type: unknown }>; required: string[] };
    expect(Object.keys(properties).at(-1)).toBe("master_volume");
    expect(Object.keys(properties).filter((field) => field.startsWith("reverb"))).toEqual([]);
    expect(Object.keys(properties)).toHaveLength(10);
    expect(required).toEqual(Object.keys(properties));
    expect(tools.map((tool) => tool.name)).toEqual(TOOLS_OFFERED_IN_ORDER);
    const offered = whatTheApiCounts(tools);
    expect(offered.optional).toEqual([]);
    expect(offered.ofMoreThanOneType).toBe(0);
  });

  it("is not told of a reverb of SAW's own, its size, its mix or a track's send to it", () => {
    for (const gone of ["shared reverb", "reverb_size", "reverb_mix", "reverb send", "Reverb stem"]) expect(SYSTEM_PROMPT).not.toContain(gone);
  });

  it("is told SAW's Reverb's Size and Mix, where a new one starts, and that they are read and set as any effect's controls are", () => {
    expect(SYSTEM_PROMPT).toContain("The Reverb's two controls are Size (0, a small room, to 100, a large hall) and Mix (0, dry, to 100, all reverb), and a new one starts at Size 50 and Mix 40; plugin_controls reads them and set_plugin_controls sets them");
  });

  it("is told SAW's own Filter is always among the effects found, beside its Reverb", () => {
    expect(SYSTEM_PROMPT).toContain('a reverb and a filter of its own, "Reverb" and "Filter" by "SAW", always among the effect plugins found');
  });

  it("is told the master volume turns the whole song down, no higher than as written, only when the user asks, and never for one track", () => {
    expect(SYSTEM_PROMPT).toContain("it turns the whole song down");
    expect(SYSTEM_PROMPT).toContain("It runs from 0 (silent) to 100, where the song plays as written, and it cannot go above 100");
    expect(SYSTEM_PROMPT).toContain('Change it only when the user asks for the whole song to be quieter ("everything is too loud"');
    expect(SYSTEM_PROMPT).toContain("never to fix one track: that is the track's fader, with mix_track");
    expect(SYSTEM_PROMPT).toContain("<project_context> gives the master volume when it is not 100");
  });

  it("is offered set_pan as one more change_track operation through amount, with no tool or field added, none optional, none of more than one type", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const tools = provider.requests[0].tools;
    const changeTrack = tools.find((tool) => tool.name === "change_track");
    const { properties, required } = changeTrack?.inputSchema as {
      properties: Record<string, { type: unknown; enum?: string[] }>;
      required: string[];
    };
    expect(tools.map((tool) => tool.name)).toEqual(TOOLS_OFFERED_IN_ORDER);
    expect(properties.operation.enum).toContain("set_pan");
    expect(Object.keys(properties)).toHaveLength(10);
    expect(required).toEqual(Object.keys(properties));
    expect(properties.amount.type).toBe("integer");
    const offered = whatTheApiCounts(tools);
    expect(offered.optional).toEqual([]);
    expect(offered.ofMoreThanOneType).toBe(0);
  });

  it("is offered set_plugin and clear_plugin as two more change_track operations through one more field, plugin, a plain string, required, within the API's limits", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const tools = provider.requests[0].tools;
    const changeTrack = tools.find((tool) => tool.name === "change_track");
    const { properties, required } = changeTrack?.inputSchema as {
      properties: Record<string, { type: unknown; enum?: string[] }>;
      required: string[];
    };
    expect(tools.map((tool) => tool.name)).toEqual(TOOLS_OFFERED_IN_ORDER);
    expect(properties.operation.enum).toEqual(expect.arrayContaining(["set_plugin", "clear_plugin"]));
    expect(properties.plugin).toEqual({ type: "string", description: expect.any(String) });
    expect(required).toEqual(Object.keys(properties));
    const offered = whatTheApiCounts(tools);
    expect(offered.optional).toEqual([]);
    expect(offered.ofMoreThanOneType).toBe(0);
  });

  it("is offered add_effect and remove_effect as two more change_track operations through plugin and amount, with no field added, within the API's limits", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const tools = provider.requests[0].tools;
    const changeTrack = tools.find((tool) => tool.name === "change_track");
    const { properties } = changeTrack?.inputSchema as { properties: Record<string, { type: unknown; enum?: string[] }> };
    expect(tools.map((tool) => tool.name)).toEqual(TOOLS_OFFERED_IN_ORDER);
    expect(properties.operation.enum).toEqual(expect.arrayContaining(["add_effect", "remove_effect", "move_effect", "effect_off", "effect_on"]));
    expect(Object.keys(properties)).toHaveLength(10);
    const offered = whatTheApiCounts(tools);
    expect(offered.optional).toEqual([]);
    expect(offered.ofMoreThanOneType).toBe(0);
  });

  it("is told each found effect's kind, the menu's groups, and to look in the kind the user asks for", () => {
    expect(SYSTEM_PROMPT).toContain("EQ, Dynamics, Delay, Reverb, Modulation, Distortion, Filter, Pitch, and Other for an effect that does not say what it is");
    expect(SYSTEM_PROMPT).toContain("When the user asks for a kind of effect, such as \"a reverb\", look in that kind first");
  });

  it("is told to add an effect only when asked, by the id <project_context> lists, and to remove one by its place", () => {
    expect(SYSTEM_PROMPT).toContain("<project_context> also lists the effect plugins SAW has found, each by name, maker and kind with its id");
    expect(SYSTEM_PROMPT).toContain("remove_effect takes one off by its place in that list, amount 1 for the first");
    expect(SYSTEM_PROMPT).toContain("Add or remove an effect only when the user asks for it");
    expect(SYSTEM_PROMPT).toContain("move_effect moves the effect in place amount on track onto the track in name, last among its effects");
  });

  it("is told to switch an effect off and on by its place only when asked, and how the track list marks one that is off", () => {
    expect(SYSTEM_PROMPT).toContain("effect_off switches the effect in place amount on track off, as the user can with its On switch, and effect_on switches it back on");
    expect(SYSTEM_PROMPT).toContain('The track list marks an effect that is off "(switched off)"');
    expect(SYSTEM_PROMPT).toContain("switch one only when the user asks");
  });

  it("is told to put a plugin on a track only when asked, by the id <project_context> lists, one call a track, and to say so when none matches", () => {
    expect(SYSTEM_PROMPT).toContain("<project_context> ends with the instrument plugins SAW has found, each by name and maker with its id");
    expect(SYSTEM_PROMPT).toContain("To put a plugin on several tracks, call set_plugin once for each track; each is a step of its own.");
    expect(SYSTEM_PROMPT).toContain("Put a plugin on a track only when the user asks for it");
    expect(SYSTEM_PROMPT).toContain("say so plainly and put no other plugin on instead");
  });

  it("is told to pan only when asked, that a pan keeps a proposal open, and that pan is change_track's undo step and not mix_track's", () => {
    expect(SYSTEM_PROMPT).toContain("Pan only when the user asks, or as part of a mix they asked for");
    expect(SYSTEM_PROMPT).toContain("Renaming, moving, duplicating, setting a glide time, panning and any other change of sound keep it open.");
    expect(SYSTEM_PROMPT).toContain(
      "A track's pan is not mix_track's: it is change_track's set_pan, and it is always an undo step with a card.",
    );
    expect(SYSTEM_PROMPT).toContain("The track list in <project_context> gives a track's pan when it is not centred.");
  });

  it("is told that while the user records its changes wait, and only reading, the view and the mix still work", () => {
    expect(SYSTEM_PROMPT).toContain("While they record, every change that would move their take or close a proposal is refused");
    expect(SYSTEM_PROMPT).toContain("change_track other than set_pan, set_glide, set_curve and change_point, set_project other than the master volume, and set_aside_proposals bring_back");
    expect(SYSTEM_PROMPT).toContain("say what you would do, and do it once they stop; reading, set_view, set_notes_behind and the mix still work.");
  });

  it("is told that an audio clip whose file is missing is silent, and what brings it back", () => {
    expect(SYSTEM_PROMPT).toContain("When <project_context> says an audio clip's file is missing, that clip is silent and nothing you do can bring its sound back");
    expect(SYSTEM_PROMPT).toContain("putting the file back in the project folder and opening the project again makes it play");
  });

  it("is told that audio does not follow the tempo, and what the card says when its bars no longer fit", () => {
    expect(SYSTEM_PROMPT).toContain("Audio does not follow the tempo");
    expect(SYSTEM_PROMPT).toContain("a slower tempo leaves silence after its audio runs out and a faster one cuts off the end of its audio");
    expect(SYSTEM_PROMPT).toContain("the card and the tool result say, a line for each, where its audio now runs out or how far it can now be lengthened");
  });

  it("is told that a trimmed or split audio clip keeps its start in its audio across a tempo change, so a split's parts no longer meet", () => {
    expect(SYSTEM_PROMPT).toContain("still starts at the same moment of its audio at any tempo");
    expect(SYSTEM_PROMPT).toContain("a slower tempo repeats a little audio at the cut and a faster one skips a little");
  });

  it("is offered set_send and remove_send to a bus named in name, with no tool or field added, none optional, none of more than one type", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    const tools = provider.requests[0].tools;
    const changeTrack = tools.find((tool) => tool.name === "change_track");
    const { properties, required } = changeTrack?.inputSchema as {
      properties: Record<string, { type: unknown; enum?: string[] }>;
      required: string[];
    };
    expect(tools.map((tool) => tool.name)).toEqual(TOOLS_OFFERED_IN_ORDER);
    expect(properties.operation.enum).toEqual(expect.arrayContaining(["set_send", "remove_send"]));
    expect(Object.keys(properties)).toHaveLength(10);
    expect(required).toEqual(Object.keys(properties));
    expect(properties.amount.type).toBe("integer");
    const offered = whatTheApiCounts(tools);
    expect(offered.optional).toEqual([]);
    expect(offered.ofMoreThanOneType).toBe(0);
  });


  it("is held to its tools' schemas only where a call changes the project at once, with no proposal in between", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");

    expect(whatTheApiCounts(provider.requests[0].tools).strictTools).toEqual(["set_project", "change_track", "change_clip", "mix_track"]);
  });

  it("is told, in the prompt and in every tool, that a proposal it closes is set aside, never that it is discarded or replaced", async () => {
    const { provider, user } = await renderApp();
    await askClaude(user, "make it 8 bars and a bit faster", "It's 8 bars now, and a little faster.");
    const everyToolInWords = provider.requests[0].tools.map((tool) => JSON.stringify(tool));

    for (const guidance of [SYSTEM_PROMPT, ...everyToolInWords]) {
      expect(guidance).not.toMatch(/discard/i);
      expect(guidance).not.toMatch(/replaces? (a|the) proposal|replaces the open one|replace this proposal|in place of one that is still open/i);
    }
    expect(SYSTEM_PROMPT).toContain("call write_notes again; the new proposal sets the open one aside (the user can bring it back)");
    expect(SYSTEM_PROMPT).toContain("Set extend to false to start a new proposal, which sets the open one aside (the user can bring it back)");
    expect(SYSTEM_PROMPT).toContain("Adding or deleting a track sets a proposal of yours that is still open aside (the user can bring it back)");
    expect(SYSTEM_PROMPT).toContain("A split, a delete, a move, a duplicate, a resize, a loop, an unloop or a create sets a proposal of yours that is still open aside (the user can bring it back)");
  });

  it("is told that an audio track holds no notes and stays empty until audio is imported", () => {
    expect(SYSTEM_PROMPT).toContain('An audio track (added with the sound "audio") holds no notes: it stays empty until audio is imported.');
    expect(SYSTEM_PROMPT).toContain("write_notes, copy_bars, transform_notes and change_clip's create are refused on it, and what it plays cannot be set");
  });

  it("is told about the key: to stay in it, and that it can set it", () => {
    expect(SYSTEM_PROMPT).toContain("Keep the notes you write in the key unless the user asks for something outside it");
    expect(SYSTEM_PROMPT).toContain("or the picked lens's card names notes that belong outside it");
    expect(SYSTEM_PROMPT).toMatch(/project_context> block that the app adds: [^.]*\bkey\b/);
    expect(SYSTEM_PROMPT).not.toMatch(/work out what key/i);
  });

  it("is told the project's range is the cycle, and that set_project sets it", () => {
    expect(SYSTEM_PROMPT).toMatch(/project_context> block that the app adds: [^.]*\bcycle\b/);
    expect(SYSTEM_PROMPT).toContain("its length in bars, the bars the cycle plays, the tempo and the key with the set_project tool");
    expect(SYSTEM_PROMPT).toContain("The cycle is given as bars, first and last, both included, and it can be set in beats");
    expect(SYSTEM_PROMPT).not.toMatch(/bars that loop|the loop\b|, loop,/i);
  });

  it("is told what turning the cycle off does, that the context says when it is off, and to do it only when asked", () => {
    expect(SYSTEM_PROMPT).toContain('The cycle can also be turned off, with cycle "off", and back on, with "on"');
    expect(SYSTEM_PROMPT).toContain("while it is off, play runs from the playhead to the end of the project and stops there");
    expect(SYSTEM_PROMPT).toContain("Otherwise turn it off or on only when the user asks");
  });

  it("is told that setting the cycle's bars or beats turns it on, unless the same call turns it off", () => {
    expect(SYSTEM_PROMPT).toContain(
      `<project_context> says when it is off. Setting the cycle's bars or beats turns it on as well, as it does when the user sets them on the ruler, unless the same call gives cycle "off".`,
    );
  });

  it("is told to make the project longer before writing past its end, and that lengthening makes no clip", () => {
    expect(SYSTEM_PROMPT).toContain("If notes the user asks for need bars beyond the end of the project, make it longer first, then write, and say that you did.");
    expect(SYSTEM_PROMPT).toContain("Lengthening changes no clip: the new bars have no clip until notes are written there.");
  });

  it("is told to count the cycle's beats as the meter does, with 0 for the bar line or the whole bar", () => {
    expect(SYSTEM_PROMPT).toContain("add cycle_start_beat, the beat of the first bar it starts on, and cycle_end_beat, the last beat of the last bar it plays, included");
    expect(SYSTEM_PROMPT).toContain("Count beats as the meter does (in 6/8 a bar has six beats, each an eighth note), and give 0 for the bar line or the whole bar");
  });

  it("is told that positions inside a bar are given in beats, to select part of a bar with 0 for the whole bar", () => {
    expect(SYSTEM_PROMPT).toContain("Positions inside a bar are given in beats, counted as the time signature counts them (in 6/8 a beat is an eighth note)");
    expect(SYSTEM_PROMPT).toContain("select_start_beat, the first beat of select_start_bar, and select_end_beat, the last beat of select_end_bar, included, each 0 for the whole bar");
  });

  it("is told it can bring back a proposal set aside, listing first and only when the user asks for it", () => {
    expect(SYSTEM_PROMPT).toContain("A proposal of yours that the user did not accept is set aside, and the set_aside_proposals tool can bring it back");
    expect(SYSTEM_PROMPT).toContain("Use it only when the user refers to an earlier proposal");
    expect(SYSTEM_PROMPT).toContain("list them first to find its number");
    expect(SYSTEM_PROMPT).toContain("bring one back only when the user asks for it");
    expect(SYSTEM_PROMPT).toMatch(/comes back as a new proposal with a new number, which the user hears and accepts or rejects/);
  });

  it("is told what set_project does and what it cannot do", () => {
    expect(SYSTEM_PROMPT).toContain("set_project");
    expect(SYSTEM_PROMPT).toMatch(/cannot save, open or create projects/);
  });

  it("is told it cannot export, and that the user exports from the File menu", () => {
    expect(SYSTEM_PROMPT).toContain("you cannot export (the user exports from File > Export to Logic…)");
  });

  it("is told each exported stem carries its track's pan and volume, without the master volume, and that the stems together sound like the mix", () => {
    expect(SYSTEM_PROMPT).toContain(
      "Each track's stem in that export is stereo and carries the track's pan and volume, and the master volume is not applied to it; played together, the stems sound like the mix before the master volume.",
    );
  });


  it("is told the export also writes the whole mix as one stereo WAV, through the buses and the master, as heard", () => {
    expect(SYSTEM_PROMPT).toContain(
      "Beside the stems, the export writes the whole mix as one stereo WAV, \"<project> Mix.wav\", as long as the stems: every exported track through its effects and fader, the buses with their effects, then the master's effects, volume and limiter, as playback sounds; a muted track the user chose to include is heard in it, as in its stem.",
    );
  });
});
