import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, onLow, project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, says } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const WHY = "Why does this work?";
const IN_C = { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] } as ProjectView["key"];
const offBeatHeld = (noteId: number, startTick: number): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch: 50, startTick, durationTicks: project.ticksPerBeat, velocity: 100, lyric: "" });
const syncopated: ProjectView = {
  ...project,
  key: IN_C,
  notes: [{ ...project.notes[0], durationTicks: project.ticksPerBeat / 2 }, offBeatHeld(3, project.ticksPerBeat / 2), offBeatHeld(4, (3 * project.ticksPerBeat) / 2), project.notes[1]],
};

async function renderApp(song: ProjectView, ...replies: string[]) {
  const bridge = createFakeBridge(song);
  const provider = createScriptedProvider(...replies.map((reply) => says(reply)));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const sentText = (provider: ReturnType<typeof createScriptedProvider>) => {
  const sent = provider.requests[0].messages.at(-1);
  return sent && "text" in sent ? sent.text : "";
};

describe("asking why some bars work", () => {
  it("is offered beside the selection only while notes are selected", async () => {
    await renderApp(syncopated);

    expect(screen.queryByRole("button", { name: WHY })).toBeNull();
    await click(screen.getByLabelText("Piano roll"), onLow);

    expect(screen.getByRole("button", { name: WHY })).toBeTruthy();
  });

  it("sends what SAW found in the selection's bars, asks from the keyboard, and changes nothing", async () => {
    const { bridge, provider, user } = await renderApp(syncopated, "Bar 1 is syncopated.");
    await click(screen.getByLabelText("Piano roll"), onLow);

    screen.getByRole("button", { name: WHY }).focus();
    await user.keyboard("{Enter}");
    await screen.findByText("Bar 1 is syncopated.");

    const text = sentText(provider);
    expect(text).toMatch(/^<project_context>\n[\s\S]*The user asks why bar 1 works\. What SAW's own tools found there, in C:\n[\s\S]*<\/project_context>\n\nWhy does bar 1 work\?$/);
    expect(text).toContain('Notable: "Synth", bar 1: syncopated, struck at beats 1.5');
    expect(text).toContain("say so rather than inventing a reason; a voice-leading line breaks a rule many styles don't keep, not a reason; word any view of your own as your own; propose no change.");
    expect(screen.getByText("Why does bar 1 work?")).toBeTruthy();
    expect(screen.queryByText(/What SAW's own tools found/), "the facts are for Claude; the panel shows the question").toBeNull();
    expect(bridge.openProposal).toBeNull();
  });

  it("is off while Claude is answering", async () => {
    const { provider, user } = await renderApp(syncopated, "Yes.");
    let letGo = () => {};
    provider.gate = new Promise((resolve) => (letGo = resolve));
    await click(screen.getByLabelText("Piano roll"), onLow);

    await user.click(screen.getByRole("button", { name: WHY }));

    await waitFor(() => expect(screen.getByRole("button", { name: WHY }).getAttribute("aria-disabled")).toBe("true"));
    await user.click(screen.getByRole("button", { name: WHY }));
    letGo();
    await screen.findByText("Yes.");
    await waitFor(() => expect(screen.getByRole("button", { name: WHY }).getAttribute("aria-disabled")).toBe("false"));
    expect(provider.requests, "a press while Claude answers asks nothing more").toHaveLength(1);
  });
});
