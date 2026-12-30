import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { LyricsCard, NoteView, ProjectView } from "../bridge";
import type { ModelRequest, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SONG = "Song";
const BEAT = project.ticksPerBeat;

const sung = (noteId: number, lyric: string, startTick: number): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch: 64, startTick, durationTicks: 2 * BEAT, velocity: 100, lyric });

const blueSky: ProjectView = { ...project, notes: [sung(1, "blue", 0), sung(2, "sky", 2 * BEAT)] };

const MADE = Date.UTC(2026, 11, 29, 20, 0);
const words = { title: "My Own", sections: [{ name: "Verse", lines: ["Late train home", "blue sky", "lights go by"] }] };
const mine: LyricsCard = { id: 2, made: MADE, yours: words, versions: [{ saved: MADE, lyrics: words }] };

const claudesOther: LyricsCard = { id: 1, made: MADE, claudes: words, yours: words, versions: [] };

const offering = (lines: string[]): ToolCall => ({ id: "o1", name: "offer_lines", input: { card: 2, section: 1, line: 2, lines, language: "en" } });

async function renderApp(lines: string[], song: ProjectView = blueSky, cardFirst: Script[] = []) {
  const bridge = createFakeBridge(song);
  bridge.savedAs = SONG;
  bridge.chats[SONG] = [];
  bridge.lyricsIn[SONG] = cardFirst.length === 0 ? [mine] : [claudesOther];
  const provider = createScriptedProvider(...cardFirst, asks(offering(lines)), says("Here are two."));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await askClaude(user, "give me other ways to sing blue sky", "Here are two.");
  return { bridge, provider, user };
}

const offers = () => screen.getByRole("group", { name: "Other lines for Verse, line 2" });
const offerOf = (words: string) => within(offers()).getByText(words).closest("li") as HTMLElement;
const toolAnswer = (request: ModelRequest) => {
  const last = request.messages.at(-1);
  return last?.role === "toolResults" ? String(last.results[0].content) : "";
};
const savedLines = (bridge: ReturnType<typeof createFakeBridge>) => bridge.lyricsIn[SONG][0].yours.sections[0].lines;

describe("Claude offering other lines for a line of the user's card", () => {
  it("shows each line with what SAW's stress check made of it, and tells Claude the same", async () => {
    const { provider } = await renderApp(["clear sky", "the sky"]);

    expect(within(offerOf("clear sky")).getByText("Fits")).toBeTruthy();
    expect(within(offerOf("the sky")).getByText("Stress falls wrong")).toBeTruthy();
    expect(offerOf("the sky").textContent).toContain('"the" on Synth, bar 1 beat 1');
    expect(toolAnswer(provider.requests[1])).toContain('"clear sky": fits');
    expect(toolAnswer(provider.requests[1])).toContain('"the sky": stress falls wrong');
  });

  it("changes only that line when the user takes one, keeping the line it replaced in the card's versions", async () => {
    const { bridge, user } = await renderApp(["clear sky", "the sky"]);

    await user.click(within(offers()).getByRole("button", { name: "Use This Line: clear sky" }));

    await waitFor(() => expect(savedLines(bridge)).toEqual(["Late train home", "clear sky", "lights go by"]));
    expect(bridge.lyricsIn[SONG][0].versions.map((kept) => kept.lyrics.sections[0].lines[1])).toContain("blue sky");
    expect(within(offerOf("clear sky")).getByText("In the card")).toBeTruthy();
    expect(within(offers()).getByText("Was: blue sky")).toBeTruthy();
  });

  it("works on a card Claude made of the user's words earlier in the same reply", async () => {
    const proposing: ToolCall = { id: "p1", name: "propose_lyrics", input: { ...words, written_by: "user" } };
    const { bridge } = await renderApp(["clear sky", "the sky"], blueSky, [asks(proposing)]);

    expect(within(offerOf("clear sky")).getByText("Fits")).toBeTruthy();
    await waitFor(() => expect(bridge.lyricsIn[SONG].map((card) => card.id)).toEqual([1, 2]));
  });

  it("says a line is not checked when the line is not on any notes yet", async () => {
    await renderApp(["clear sky", "grey sky"], { ...project, notes: [] });

    expect(within(offerOf("clear sky")).getByText("Not checked")).toBeTruthy();
    expect(within(offers()).queryByText("Fits")).toBeNull();
  });

  it("is saved in the chat as what was offered", async () => {
    const { bridge } = await renderApp(["clear sky", "the sky"]);

    await waitFor(() => expect(bridge.chats[SONG].at(-1)?.steps).toContainEqual(expect.stringContaining('Offered other lines for line 2 of Verse on lyrics card 2 ("blue sky")')));
  });

  it("offers no button once the user has changed the line by hand", async () => {
    const { user } = await renderApp(["clear sky", "the sky"]);
    await user.click(screen.getByRole("button", { name: "Lyrics" }));
    const list = screen.getByRole("region", { name: "Lyrics list" });
    await user.click(within(within(list).getByRole("list", { name: "Every lyrics card" })).getByRole("button", { name: /^My Own/ }));
    const verse = within(list).getByRole("textbox", { name: "Verse" });
    await user.clear(verse);
    await user.type(verse, "Late train home{enter}my sky{enter}lights go by");
    await user.click(within(list).getByRole("button", { name: "Back to the list" }));
    await user.click(within(list).getByRole("button", { name: "Back to chat" }));

    expect(within(offers()).queryAllByRole("button")).toEqual([]);
    expect(within(offers()).getByText(/has changed in the card since/)).toBeTruthy();
  });
});
