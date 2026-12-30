import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { Lyrics, LyricsCard, SavedChatEntry } from "../bridge";
import type { ModelRequest, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { chooseFromChatMenu } from "../testing/chatMenu";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;
type User = ReturnType<typeof userEvent.setup>;

const SONG = "Song";

async function renderApp(scripts: Script[], setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge(project);
  bridge.savedAs = SONG;
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const nightLine: Lyrics = {
  title: "Night Line",
  sections: [
    { name: "Verse", lines: ["Late train home"] },
    { name: "Chorus", lines: ["Hold on"] },
    { name: "Bridge", lines: ["Lights go by"] },
  ],
};
const MADE = Date.UTC(2026, 11, 9, 20, 0);
const claudesCard: LyricsCard = { id: 1, made: MADE, claudes: nightLine, yours: nightLine, versions: [] };
const conversation: SavedChatEntry[] = [
  { from: "user", text: "write a song" },
  { from: "claude", text: "Here are some words.", lyrics: [1] },
];
const reopened = (fake: Fake) => {
  fake.chats[SONG] = conversation;
  fake.lyricsIn[SONG] = [claudesCard];
};

const proposing = (lyrics: Lyrics, writtenBy: string): ToolCall => ({ id: "p1", name: "propose_lyrics", input: { ...lyrics, written_by: writtenBy } });
const listing: ToolCall = { id: "l1", name: "lyrics_list", input: { operation: "list", card: -1, version: -1 } };

const lyricsButton = () => screen.getByRole("button", { name: "Lyrics" });
const list = () => screen.getByRole("region", { name: "Lyrics list" });
const panelCard = () => within(list()).getByRole("group", { name: "Lyrics" });
const chatCard = () => screen.getAllByRole("group", { name: "Lyrics" })[0];
const textbox = (card: HTMLElement, name: string) => within(card).getByRole("textbox", { name }) as HTMLInputElement | HTMLTextAreaElement;
const button = (card: HTMLElement, name: string) => within(card).getByRole("button", { name }) as HTMLButtonElement;
const versionsListed = () => within(within(list()).getByRole("list", { name: "Versions" })).queryAllByRole("button");
const savedCard = (bridge: Fake, at = 0) => bridge.lyricsIn[SONG][at];
const sectionNames = (lyrics: Lyrics) => lyrics.sections.map((section) => section.name);

async function openCard(user: User, title: string) {
  await user.click(lyricsButton());
  const listed = within(within(list()).getByRole("list", { name: "Every lyrics card" })).getAllByRole("button");
  await user.click(listed.find((each) => each.textContent?.startsWith(title))!);
}

const leaveTheCard = (user: User) => user.click(screen.getByLabelText("Ask Claude"));

const lastQuestion = (request: ModelRequest) => {
  const last = request.messages.at(-1);
  return last?.role === "user" ? last.text : "";
};

const toolAnswer = (request: ModelRequest) => {
  const last = request.messages.at(-1);
  return last?.role === "toolResults" ? last.results[0] : undefined;
};

describe("a lyrics card in the Lyrics panel", () => {
  it("can be edited after Clear chat, and Put on notes works from there", async () => {
    const { bridge, user } = await renderApp([], reopened);
    await screen.findAllByRole("group", { name: "Lyrics" });
    await chooseFromChatMenu(user, "Clear chat");
    await user.click(screen.getByRole("button", { name: "Clear" }));
    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));

    await openCard(user, "Night Line");
    await user.type(textbox(panelCard(), "Chorus"), " tight");
    await waitFor(() => expect(savedCard(bridge).yours.sections[1].lines).toEqual(["Hold on tight"]));
    await user.click(button(panelCard(), "Put on notes"));

    expect(bridge.putWordsCalls.map((put) => put.words)).toEqual(["Late train home\nHold on tight\nLights go by"]);
  });

  it("shows the current words editable above the versions", async () => {
    const { user } = await renderApp([], reopened);
    await openCard(user, "Night Line");

    const card = panelCard();
    const versions = within(list()).getByRole("list", { name: "Versions" });
    expect(card.compareDocumentPosition(versions) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(textbox(card, "Title").value).toBe("Night Line");
  });

  it("changes the title, renames, adds, removes and moves sections, and the chat's card shows the same", async () => {
    const { bridge, user } = await renderApp([], reopened);
    await openCard(user, "Night Line");
    const card = panelCard();

    await user.clear(textbox(card, "Title"));
    await user.type(textbox(card, "Title"), "Last Train");
    await user.clear(textbox(card, "Section 2 Name"));
    await user.type(textbox(card, "Section 2 Name"), "Hook");
    await user.click(button(card, "Move Up, Hook"));
    await user.click(button(card, "Add Section"));
    await user.type(textbox(card, "Section 4"), "New words");
    await user.click(button(card, "Remove, Bridge"));

    await waitFor(() => expect(sectionNames(savedCard(bridge).yours)).toEqual(["Hook", "Verse", "Section 4"]));
    expect(savedCard(bridge).yours.title).toBe("Last Train");
    await user.click(within(list()).getByRole("button", { name: "Back to the list" }));
    await user.click(within(list()).getByRole("button", { name: "Back to chat" }));
    expect(textbox(chatCard(), "Title").value).toBe("Last Train");
    expect(within(chatCard()).getAllByRole("region").map((section) => section.getAttribute("aria-label"))).toEqual(["Hook", "Verse", "Section 4"]);
  });

  it("keeps the words of a removed section in a version, so they can be made current again", async () => {
    const { bridge, user } = await renderApp([], reopened);
    await openCard(user, "Night Line");

    await user.type(textbox(panelCard(), "Bridge"), " slow");
    await user.click(button(panelCard(), "Remove, Bridge"));

    await waitFor(() => expect(sectionNames(savedCard(bridge).yours)).toEqual(["Verse", "Chorus"]));
    expect(savedCard(bridge).versions.map((kept) => kept.lyrics.sections[2]?.lines)).toEqual([["Lights go by slow"]]);
    await user.click(versionsListed()[1]);
    await user.click(within(list()).getByRole("button", { name: "Make current" }));
    await waitFor(() => expect(sectionNames(savedCard(bridge).yours)).toEqual(["Verse", "Chorus", "Bridge"]));
  });

  it("is worked from the keyboard: a moved section's button keeps the focus, and Add Section focuses the new name", async () => {
    const { user } = await renderApp([], reopened);
    await openCard(user, "Night Line");
    const card = panelCard();

    button(card, "Move Down, Verse").focus();
    await user.keyboard("{Enter}");
    expect(document.activeElement).toBe(button(card, "Move Down, Verse"));
    await user.keyboard("{Enter}");
    expect(document.activeElement).toBe(button(card, "Move Up, Verse"));

    button(card, "Add Section").focus();
    await user.keyboard("{Enter}");
    expect(document.activeElement).toBe(textbox(card, "Section 4 Name"));
  });

  it("moves the focus after Remove to the next section's name, or to Add Section after the last", async () => {
    const { user } = await renderApp([], reopened);
    await openCard(user, "Night Line");
    const card = panelCard();

    button(card, "Remove, Verse").focus();
    await user.keyboard("{Enter}");
    expect(document.activeElement).toBe(textbox(card, "Section 1 Name"));
    expect((document.activeElement as HTMLInputElement).value).toBe("Chorus");

    button(card, "Remove, Bridge").focus();
    await user.keyboard("{Enter}");
    expect(document.activeElement).toBe(button(card, "Add Section"));
  });

  it("tells Claude the new title and section names in the next message", async () => {
    const { provider, user } = await renderApp([says("Nice.")], reopened);
    await openCard(user, "Night Line");
    await user.clear(textbox(panelCard(), "Title"));
    await user.type(textbox(panelCard(), "Title"), "Last Train");
    await user.clear(textbox(panelCard(), "Section 2 Name"));
    await user.type(textbox(panelCard(), "Section 2 Name"), "Hook");
    await user.click(within(list()).getByRole("button", { name: "Back to the list" }));
    await user.click(within(list()).getByRole("button", { name: "Back to chat" }));

    await askClaude(user, "how is it?", "Nice.");

    const asked = lastQuestion(provider.requests[0]);
    expect(asked).toContain('"title":"Last Train"');
    expect(asked).toContain('"name":"Hook"');
  });
});

describe("lyrics of the user's own", () => {
  it("start from New Lyrics as an empty card with its title focused, with no Claude's original anywhere", async () => {
    const { bridge, user } = await renderApp([]);
    await user.click(lyricsButton());
    expect(within(list()).getByText("No lyrics yet. Start your own with New Lyrics, or ask Claude for some.")).toBeTruthy();

    await user.click(within(list()).getByRole("button", { name: "New Lyrics" }));

    const card = panelCard();
    expect(document.activeElement).toBe(textbox(card, "Title"));
    expect(textbox(card, "Title").value).toBe("Untitled");
    expect(within(card).queryByRole("group", { name: "Which lyrics" })).toBeNull();
    expect(list().textContent).not.toContain("Claude");
    await waitFor(() => expect(bridge.lyricsIn[SONG]).toHaveLength(1));
    expect(savedCard(bridge)).not.toHaveProperty("claudes");
  });

  it("leave nothing behind when New Lyrics is left untouched", async () => {
    const { bridge, user } = await renderApp([]);
    await user.click(lyricsButton());
    await user.click(within(list()).getByRole("button", { name: "New Lyrics" }));
    await waitFor(() => expect(bridge.lyricsIn[SONG]).toHaveLength(1));

    await user.click(within(list()).getByRole("button", { name: "Back to the list" }));

    await waitFor(() => expect(bridge.lyricsIn[SONG]).toEqual([]));
    expect(within(list()).getByText("No lyrics yet. Start your own with New Lyrics, or ask Claude for some.")).toBeTruthy();
  });

  it("are kept when typed and left, and come back when the song opens again", async () => {
    const first = await renderApp([]);
    await first.user.click(lyricsButton());
    await first.user.click(within(list()).getByRole("button", { name: "New Lyrics" }));
    await first.user.clear(textbox(panelCard(), "Title"));
    await first.user.type(textbox(panelCard(), "Title"), "My Own");
    await first.user.type(textbox(panelCard(), "Section 1"), "A line of mine");
    await leaveTheCard(first.user);
    await waitFor(() => expect(savedCard(first.bridge).versions).toHaveLength(1));
    const saved = first.bridge.lyricsIn[SONG];
    cleanup();

    const { user } = await renderApp([], (fake) => (fake.lyricsIn[SONG] = saved));
    await openCard(user, "My Own");

    expect(textbox(panelCard(), "Section 1").value).toBe("A line of mine");
    expect(versionsListed().map((each) => each.textContent)).toEqual([expect.stringMatching(/^Version 1, .* \(current\)$/)]);
  });

  it("split a pasted lyric into sections at its headings, keeping every line", async () => {
    const { bridge, user } = await renderApp([]);
    await user.click(lyricsButton());
    await user.click(within(list()).getByRole("button", { name: "New Lyrics" }));

    await user.click(textbox(panelCard(), "Section 1"));
    await user.paste("[Verse 1]\nLate train home\n\nChorus:\nHold on\nHold on");

    await waitFor(() => expect(savedCard(bridge).yours.sections).toEqual([
      { name: "Verse 1", lines: ["Late train home"] },
      { name: "Chorus", lines: ["Hold on", "Hold on"] },
    ]));
  });

  it("are put on notes like Claude's", async () => {
    const { bridge, user } = await renderApp([]);
    await user.click(lyricsButton());
    await user.click(within(list()).getByRole("button", { name: "New Lyrics" }));
    await user.type(textbox(panelCard(), "Section 1"), "Twinkle twinkle");

    await user.click(button(panelCard(), "Put on notes"));

    expect(bridge.putWordsCalls.map((put) => put.words)).toEqual(["Twinkle twinkle"]);
  });

  it("are given to Claude as started by the user, and listed by title with the user's versions only", async () => {
    const own: LyricsCard = { id: 2, made: MADE, yours: { title: "My Own", sections: [{ name: "Verse", lines: ["Mine"] }] }, versions: [] };
    own.versions = [{ saved: MADE, lyrics: own.yours }];
    const { provider, user } = await renderApp([asks(listing), says("Found it.")], (fake) => {
      reopened(fake);
      fake.lyricsIn[SONG] = [claudesCard, own];
    });

    await askClaude(user, "what do you think of My Own?", "Found it.");

    expect(lastQuestion(provider.requests[0])).toContain('Lyrics card 2, started by the user: {"title":"My Own"');
    expect(lastQuestion(provider.requests[0])).toContain("Lyrics card 1: {");
    const listed = JSON.parse(toolAnswer(provider.requests[1])!.content) as { lyrics: { card: number; title: string; started_by: string; versions: { name: string }[] }[] };
    expect(listed.lyrics.find((card) => card.card === 2)).toMatchObject({ title: "My Own", started_by: "the user", versions: [{ version: 1, name: "Version 1" }] });
    expect(listed.lyrics.find((card) => card.card === 1)).toMatchObject({ started_by: "you" });
  });

  it("are what Claude makes when it puts the user's own words on a card", async () => {
    const { bridge, user } = await renderApp([asks(proposing(nightLine, "user")), says("Here is your card.")]);
    await askClaude(user, "make a card of my lyric", "Here is your card.");

    await waitFor(() => expect(bridge.lyricsIn[SONG]).toHaveLength(1));
    expect(savedCard(bridge)).not.toHaveProperty("claudes");
    expect(savedCard(bridge).versions.map((kept) => kept.lyrics)).toEqual([nightLine]);
    await user.type(textbox(chatCard(), "Chorus"), " tight");
    expect(within(chatCard()).queryByRole("group", { name: "Which lyrics" })).toBeNull();
  });

  it("are refused from Claude without saying who wrote the words", async () => {
    const { bridge, provider, user } = await renderApp([asks({ id: "p1", name: "propose_lyrics", input: nightLine }), says("Sorry.")]);
    await askClaude(user, "write a song", "Sorry.");

    expect(toolAnswer(provider.requests[1])).toMatchObject({ isError: true, content: expect.stringContaining("written_by") });
    expect(bridge.lyricsIn[SONG] ?? []).toEqual([]);
  });
});
