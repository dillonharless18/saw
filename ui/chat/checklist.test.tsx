import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { SavedChatEntry } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude, claudeHasAnswered } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, stalls, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const SONG = "Song";

async function renderApp(scripts: Script[], setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge(project);
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

let calls = 0;
const checklist = (drums: string, bass: string, chords: string): ToolCall => ({
  id: `c${++calls}`,
  name: "update_checklist",
  input: {
    title: "Building the verse",
    steps: [
      { step: "Drums", state: drums },
      { step: "Bass", state: bass },
      { step: "Chords", state: chords },
    ],
  },
});

const plans = () => screen.queryAllByRole("group", { name: "Claude's plan" });
const thePlan = () => screen.findByRole("group", { name: "Claude's plan" });

const stepsShown = (plan: HTMLElement) =>
  within(plan)
    .getAllByRole("listitem")
    .map((item) => `${within(item).getByRole("img").getAttribute("aria-label")}: ${item.querySelector(".checklist-words")?.textContent}`);

async function ask(user: ReturnType<typeof userEvent.setup>, question: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
}

describe("the checklist Claude keeps for a request with several steps", () => {
  it("shows its title and steps, each in its state, while Claude works", async () => {
    const { user } = await renderApp([asks(checklist("working", "not_started", "not_started")), stalls("Writing the drums…")]);
    await ask(user, "build the verse");

    const plan = await thePlan();

    expect(within(plan).getByText("Building the verse")).toBeTruthy();
    expect(stepsShown(plan)).toEqual(["Working on now: Drums", "Not started: Bass", "Not started: Chords"]);
  });

  it("is updated in place as Claude goes, not shown again", async () => {
    const { user } = await renderApp([
      asks(checklist("working", "not_started", "not_started")),
      asks(checklist("done", "working", "not_started")),
      stalls("Writing the bass…"),
    ]);
    await ask(user, "build the verse");
    await screen.findByText("Writing the bass…");

    expect(plans()).toHaveLength(1);
    expect(stepsShown(plans()[0])).toEqual(["Done: Drums", "Working on now: Bass", "Not started: Chords"]);
  });

  it("stays on Claude's reply when it ends, as it last stood, and leaves the step list to the other steps", async () => {
    const { user } = await renderApp([
      asks(checklist("working", "not_started", "not_started")),
      asks(checklist("done", "done", "done")),
      says("The verse is built."),
    ]);
    await askClaude(user, "build the verse", "The verse is built.");

    expect(plans()).toHaveLength(1);
    expect(stepsShown(plans()[0])).toEqual(["Done: Drums", "Done: Bass", "Done: Chords"]);
    expect(screen.queryByRole("group", { name: "Steps Claude took" })).toBeNull();
    expect(screen.queryByText(/checklist/i)).toBeNull();
  });

  it("is re-planned in place after a message sent mid-reply, and stays one checklist on Claude's reply below that message", async () => {
    let release = () => {};
    const held = new Promise<void>((go) => (release = go));
    const afterTheHold: Script = async function* () {
      await held;
      yield* asks(checklist("done", "working", "not_started"));
    };
    const replanned: ToolCall = {
      id: "replanned",
      name: "update_checklist",
      input: { title: "Building the verse", steps: [{ step: "Drums", state: "done" }, { step: "Bass", state: "done" }, { step: "Pad, not chords", state: "done" }] },
    };
    const { provider, user } = await renderApp([asks(checklist("working", "not_started", "not_started")), afterTheHold, asks(replanned), says("A pad instead of chords.")]);
    await ask(user, "build the verse");
    await thePlan();

    await user.keyboard("use a pad, not chords{Enter}");
    release();
    await screen.findByText("A pad instead of chords.");
    await claudeHasAnswered();

    expect(JSON.stringify(provider.requests[2].messages)).toContain("use a pad, not chords");
    expect(plans()).toHaveLength(1);
    expect(stepsShown(plans()[0])).toEqual(["Done: Drums", "Done: Bass", "Done: Pad, not chords"]);
    const sentMidReply = screen.getByText("use a pad, not chords").closest("[data-entry]") as HTMLElement;
    expect(sentMidReply.compareDocumentPosition(plans()[0]) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(plans()[0].closest(".from-claude")).not.toBeNull();
  });

  it("shows the step Claude was working on as not started when the reply is stopped", async () => {
    const { user } = await renderApp([asks(checklist("done", "working", "not_started")), stalls("Writing the bass…")]);
    await ask(user, "build the verse");
    await screen.findByText("Writing the bass…");

    await user.click(screen.getByRole("button", { name: "Stop" }));
    await claudeHasAnswered();

    expect(plans()).toHaveLength(1);
    expect(stepsShown(plans()[0])).toEqual(["Done: Drums", "Not started: Bass", "Not started: Chords"]);
    expect(plans()[0].closest(".from-claude")?.textContent).toContain("Writing the bass…");
  });

  it("shows the step Claude was working on as not started when the reply fails", async () => {
    const { user } = await renderApp([asks(checklist("done", "working", "not_started")), new Error("the connection dropped")]);
    await ask(user, "build the verse");
    await screen.findByText(/the connection dropped/);
    await claudeHasAnswered();

    expect(stepsShown(await thePlan())).toEqual(["Done: Drums", "Not started: Bass", "Not started: Chords"]);
  });

  it("is saved with the chat, as it last stood", async () => {
    const { bridge, user } = await renderApp(
      [asks(checklist("working", "not_started", "not_started")), asks(checklist("done", "working", "not_started")), stalls("Writing the bass…")],
      (fake) => (fake.savedAs = SONG),
    );
    await ask(user, "build the verse");
    await screen.findByText("Writing the bass…");
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await claudeHasAnswered();

    await waitFor(() =>
      expect(bridge.chats[SONG]?.find((entry) => entry.from !== "user")?.checklist).toEqual({
        title: "Building the verse",
        steps: [
          { step: "Drums", state: "done" },
          { step: "Bass", state: "not_started" },
          { step: "Chords", state: "not_started" },
        ],
      }),
    );
  });

  it("shows again when the saved chat is reopened", async () => {
    const earlier: SavedChatEntry[] = [
      { from: "user", text: "build the verse" },
      {
        from: "claude",
        text: "Drums are in; I stopped before the bass.",
        checklist: { title: "Building the verse", steps: [{ step: "Drums", state: "done" }, { step: "Bass", state: "not_started" }] },
      },
    ];
    await renderApp([], (fake) => {
      fake.savedAs = SONG;
      fake.chats[SONG] = earlier;
    });

    const plan = await thePlan();

    expect(plan.closest(".is-earlier")).not.toBeNull();
    expect(stepsShown(plan)).toEqual(["Done: Drums", "Not started: Bass"]);
  });
});

describe("the update_checklist tool", () => {
  it("is offered to Claude as a tool that is not strict, taking a title and the steps", async () => {
    const { provider, user } = await renderApp([says("Hello.")]);
    await askClaude(user, "hi", "Hello.");

    const tool = offeredTool(provider.requests[0], "update_checklist");
    expect(tool.strict).toBe(false);
    expect((tool.inputSchema as { required: string[] }).required).toEqual(["title", "steps"]);
  });

  it("refuses two steps working at once, and Claude is told why", async () => {
    const twoWorking = { ...checklist("working", "working", "not_started") };
    const { provider, user } = await renderApp([asks(twoWorking), says("One at a time, then.")]);
    await askClaude(user, "build the verse", "One at a time, then.");

    expect(provider.requests[1].messages.at(-1)).toMatchObject({
      role: "toolResults",
      results: [{ isError: true, content: expect.stringMatching(/one step working/) }],
    });
    expect(plans()).toHaveLength(0);
  });

  it("is in the system prompt for three or more steps, and never for a quick, single change", () => {
    expect(SYSTEM_PROMPT).toMatch(/three or more steps[^.]*update_checklist/);
    expect(SYSTEM_PROMPT).toMatch(/Never use it for a quick, single change/);
  });
});
