import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { chooseFromChatMenu } from "../testing/chatMenu";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { Lyrics, LyricsCard, SavedChatEntry } from "../bridge";
import { lyricsAsText, withSectionText } from "../model/lyrics";
import type { ModelRequest, ToolCall } from "../model/provider";
import { SYSTEM_PROMPT } from "./systemPrompt";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { whenText } from "./LyricsList";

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
  ],
};
const firstEdit = withSectionText(nightLine, 1, "Hold on tight");
const secondEdit = withSectionText(nightLine, 1, "Let go");
const dayLine: Lyrics = { title: "Day Line", sections: [{ name: "Verse", lines: ["Morning bus"] }] };
const noonLine: Lyrics = { title: "Noon Line", sections: [{ name: "Verse", lines: ["Lunch break"] }] };

const MADE = Date.UTC(2026, 11, 9, 20, 0);
const minutes = (count: number) => count * 60_000;

const editedTwice: LyricsCard = {
  id: 1,
  made: MADE,
  claudes: nightLine,
  yours: secondEdit,
  versions: [
    { saved: MADE + minutes(5), lyrics: firstEdit },
    { saved: MADE + minutes(9), lyrics: secondEdit },
  ],
};
const keptAfterClearChat: LyricsCard = { id: 2, made: MADE + minutes(60), claudes: dayLine, yours: dayLine, versions: [] };
const newest: LyricsCard = { id: 3, made: MADE + minutes(120), claudes: noonLine, yours: noonLine, versions: [] };

const conversation: SavedChatEntry[] = [
  { from: "user", text: "write a verse and chorus" },
  { from: "claude", text: "Here are some words.", lyrics: [1] },
  { from: "claude", text: "And more.", lyrics: [3] },
];

const reopened = (fake: Fake) => {
  fake.chats[SONG] = conversation;
  fake.lyricsIn[SONG] = [editedTwice, keptAfterClearChat, newest];
};

const proposing = (lyrics: Lyrics): ToolCall => ({ id: "l1", name: "propose_lyrics", input: { ...lyrics, written_by: "claude" } });
const listing = (id: string, input: { operation: string; card: number; version: number }): ToolCall => ({ id, name: "lyrics_list", input });

const lyricsButton = () => screen.getByRole("button", { name: "Lyrics" });
const list = () => screen.getByRole("region", { name: "Lyrics list" });
const cardsListed = () => within(within(list()).getByRole("list", { name: "Every lyrics card" })).getAllByRole("button");
const versionsListed = () => within(within(list()).getByRole("list", { name: "Versions" })).getAllByRole("button");
const chatCard = () => screen.getAllByRole("group", { name: "Lyrics" })[0];
const box = (card: HTMLElement, section: string) => within(card).getByRole("textbox", { name: section }) as HTMLTextAreaElement;

async function openCard(user: User, title: string) {
  await user.click(lyricsButton());
  await user.click(cardsListed().find((button) => button.textContent?.startsWith(title))!);
}

const toolAnswer = (request: ModelRequest) => {
  const last = request.messages.at(-1);
  return last?.role === "toolResults" ? last.results[0] : undefined;
};

describe("the Lyrics list", () => {
  it("shows every lyrics card in the project, newest first, each by its title and when it was made, the chat's cards included", async () => {
    const { user } = await renderApp([], reopened);
    await screen.findAllByRole("group", { name: "Lyrics" });

    await user.click(lyricsButton());

    expect(cardsListed().map((button) => button.textContent)).toEqual([
      `Noon Line, made ${whenText(newest.made)}`,
      `Day Line, made ${whenText(keptAfterClearChat.made)}`,
      `Night Line, made ${whenText(MADE)}`,
    ]);
    expect(lyricsButton().getAttribute("aria-pressed")).toBe("true");
  });

  it("shows a card's history: Claude's original, then each saved version with its time, the current one marked", async () => {
    const { user } = await renderApp([], reopened);
    await openCard(user, "Night Line");

    expect(versionsListed().map((button) => button.textContent)).toEqual([
      `Claude's original, ${whenText(MADE)}`,
      `Version 1, ${whenText(MADE + minutes(5))}`,
      `Version 2, ${whenText(MADE + minutes(9))} (current)`,
    ]);
  });

  it("shows a chosen version's words, and copies them", async () => {
    const { bridge, user } = await renderApp([], reopened);
    await openCard(user, "Night Line");

    await user.click(versionsListed()[0]);

    const shown = within(list()).getByRole("group", { name: "Claude's original of Night Line" });
    expect(shown.textContent).toContain("Hold on");
    await user.click(within(shown).getByRole("button", { name: "Copy" }));
    expect(bridge.copied).toEqual([lyricsAsText(nightLine)]);
  });

  it("makes an old version current by adding it as a new version, keeping every other, and the chat's card shows it", async () => {
    const { bridge, user } = await renderApp([], reopened);
    await openCard(user, "Night Line");

    await user.click(versionsListed()[1]);
    await user.click(within(list()).getByRole("button", { name: "Make current" }));

    await waitFor(() => expect(bridge.lyricsIn[SONG][0].versions).toHaveLength(3));
    const kept = bridge.lyricsIn[SONG][0];
    expect(kept.versions.slice(0, 2)).toEqual(editedTwice.versions);
    expect(kept.versions[2].lyrics).toEqual(firstEdit);
    expect(kept.yours).toEqual(firstEdit);
    expect(versionsListed().at(-1)!.textContent).toMatch(/^Version 3, .* \(current\)$/);
    expect((within(list()).getByRole("button", { name: "Make current" }) as HTMLButtonElement).disabled).toBe(true);

    await user.click(within(list()).getByRole("button", { name: "Back to the list" }));
    await user.click(within(list()).getByRole("button", { name: "Back to chat" }));
    expect(box(chatCard(), "Chorus").value).toBe("Hold on tight");
  });
});

describe("a lyrics card's saved versions", () => {
  it("are saved when the user clicks away from the card, not on each keystroke nor on moving between its boxes", async () => {
    const { bridge, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    await askClaude(user, "write a verse and chorus", "Here are some words.");
    const card = await screen.findByRole("group", { name: "Lyrics" });

    await user.type(box(card, "Chorus"), " tight");
    await user.click(box(card, "Verse"));
    await waitFor(() => expect(bridge.lyricsIn[SONG]?.[0].yours).toEqual(firstEdit));
    expect(bridge.lyricsIn[SONG][0].versions).toEqual([]);

    await user.click(screen.getByLabelText("Ask Claude"));
    await waitFor(() => expect(bridge.lyricsIn[SONG][0].versions.map((kept) => kept.lyrics)).toEqual([firstEdit]));

    await user.click(box(card, "Chorus"));
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.clear(box(card, "Chorus"));
    await user.type(box(card, "Chorus"), "Let go");
    await user.click(screen.getByLabelText("Ask Claude"));
    await waitFor(() => expect(bridge.lyricsIn[SONG][0].versions.map((kept) => kept.lyrics)).toEqual([firstEdit, secondEdit]));
  });

  it("stay in the Lyrics list, and in the saved project, when the chat is cleared", async () => {
    const { bridge, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    await askClaude(user, "write a verse and chorus", "Here are some words.");

    await chooseFromChatMenu(user, "Clear chat");
    await user.click(screen.getByRole("button", { name: "Clear" }));

    await waitFor(() => expect(bridge.chats[SONG]).toEqual([]));
    expect(bridge.lyricsIn[SONG]).toMatchObject([{ id: 1, claudes: nightLine }]);
    expect(screen.queryAllByRole("group", { name: "Lyrics" })).toEqual([]);
    await user.click(lyricsButton());
    expect(cardsListed().map((button) => button.textContent)).toEqual([expect.stringMatching(/^Night Line, made /)]);
  });

  it("reopen with the project, in the chat's card and in the list", async () => {
    const { user } = await renderApp([], reopened);

    const card = (await screen.findAllByRole("group", { name: "Lyrics" }))[0];
    expect(box(card, "Chorus").value).toBe("Let go");
    await openCard(user, "Night Line");
    expect(versionsListed()).toHaveLength(3);
  });
});

describe("Claude reading the project's lyrics", () => {
  it("lists every card with its versions and the time now, and reads the version asked for", async () => {
    const { provider, user } = await renderApp(
      [
        asks(listing("r1", { operation: "list", card: -1, version: -1 })),
        asks(listing("r2", { operation: "read", card: 1, version: 1 })),
        says("Here is your first edit."),
      ],
      reopened,
    );
    await askClaude(user, "go back to the chorus from yesterday", "Here is your first edit.");

    const listed = JSON.parse(toolAnswer(provider.requests[1])!.content) as { now: unknown; lyrics: { card: number }[] };
    expect(listed.now).toEqual(expect.any(String));
    expect(listed.lyrics.map((card) => card.card)).toEqual([3, 2, 1]);
    expect(listed.lyrics[2]).toEqual({
      card: 1,
      title: "Night Line",
      started_by: "you",
      made: new Date(MADE).toISOString(),
      versions: [
        { version: 0, name: "Claude's original", saved: new Date(MADE).toISOString() },
        { version: 1, name: "Version 1", saved: new Date(MADE + minutes(5)).toISOString() },
        { version: 2, name: "Version 2", saved: new Date(MADE + minutes(9)).toISOString() },
      ],
    });
    const read = JSON.parse(toolAnswer(provider.requests[2])!.content);
    expect(read).toMatchObject({ card: 1, version: 1, name: "Version 1", lyrics: firstEdit });
  });

  it("is told when the card or version asked for is not there, and changes nothing", async () => {
    const { bridge, provider, user } = await renderApp(
      [asks(listing("r1", { operation: "read", card: 9, version: 0 })), asks(listing("r2", { operation: "read", card: 1, version: 7 })), says("Sorry.")],
      reopened,
    );
    await askClaude(user, "read me the old one", "Sorry.");

    expect(toolAnswer(provider.requests[1])).toMatchObject({ isError: true, content: expect.stringContaining("no lyrics card 9") });
    expect(toolAnswer(provider.requests[2])).toMatchObject({ isError: true, content: expect.stringContaining("no version 7") });
    expect(bridge.lyricsIn[SONG] ?? [editedTwice, keptAfterClearChat, newest]).toEqual([editedTwice, keptAfterClearChat, newest]);
  });
});

describe("Claude making an old lyrics version current", () => {
  const makingCurrent = (id: string, version: number): ToolCall => listing(id, { operation: "make_current", card: 1, version });

  it("adds the version as a new one, marked current, keeps every earlier one, and the chat's card shows its words", async () => {
    const { bridge, provider, user } = await renderApp([asks(makingCurrent("m1", 1)), says("Your first edit is back.")], reopened);
    await askClaude(user, "put my first edit back", "Your first edit is back.");

    expect(toolAnswer(provider.requests[1])).toMatchObject({ isError: false, content: expect.stringContaining("version 3") });
    await waitFor(() => expect(bridge.lyricsIn[SONG][0].versions).toHaveLength(3));
    const kept = bridge.lyricsIn[SONG][0];
    expect(kept.versions.slice(0, 2)).toEqual(editedTwice.versions);
    expect(kept.versions[2].lyrics).toEqual(firstEdit);
    expect(kept.yours).toEqual(firstEdit);
    expect(kept.claudes).toEqual(nightLine);
    expect(box(chatCard(), "Chorus").value).toBe("Hold on tight");
    await openCard(user, "Night Line");
    expect(versionsListed().at(-1)!.textContent).toMatch(/^Version 3, .* \(current\)$/);
  });

  it("is refused for the version that already holds the current words, as the greyed-out button is, and changes nothing", async () => {
    const { bridge, provider, user } = await renderApp(
      [asks(makingCurrent("m1", 2)), asks(makingCurrent("m2", -1)), says("It already is.")],
      reopened,
    );
    await askClaude(user, "put my last edit back", "It already is.");

    expect(toolAnswer(provider.requests[1])).toMatchObject({ isError: true, content: expect.stringContaining("already the user's current words") });
    expect(toolAnswer(provider.requests[2])).toMatchObject({ isError: true, content: expect.stringContaining("-1, the current words, is current already") });
    expect(bridge.lyricsIn[SONG] ?? [editedTwice, keptAfterClearChat, newest]).toEqual([editedTwice, keptAfterClearChat, newest]);
    expect(box(chatCard(), "Chorus").value).toBe("Let go");
  });

  it("keeps the user's unsaved words as a version first, as clicking away from the card to the Lyrics list does", async () => {
    const draft = withSectionText(nightLine, 1, "Still typing");
    const drafting = (fake: Fake) => {
      reopened(fake);
      fake.lyricsIn[SONG] = [{ ...editedTwice, yours: draft }, keptAfterClearChat, newest];
    };
    const { bridge, provider, user } = await renderApp([asks(makingCurrent("m1", 1)), says("Your first edit is back.")], drafting);
    await askClaude(user, "put my first edit back", "Your first edit is back.");

    expect(toolAnswer(provider.requests[1])!.content).toContain("kept as version 4, the user's unsaved words are kept as version 3");
    await waitFor(() => expect(bridge.lyricsIn[SONG][0].versions.map((kept) => kept.lyrics)).toEqual([firstEdit, secondEdit, draft, firstEdit]));
    expect(bridge.lyricsIn[SONG][0].yours).toEqual(firstEdit);
  });

  it("is refused making the same version current twice in one answer, since the first made it current", async () => {
    const { bridge, provider, user } = await renderApp([asks(makingCurrent("m1", 1)), asks(makingCurrent("m2", 1)), says("Done.")], reopened);
    await askClaude(user, "put my first edit back", "Done.");

    expect(toolAnswer(provider.requests[2])).toMatchObject({ isError: true, content: expect.stringContaining("already the user's current words") });
    await waitFor(() => expect(bridge.lyricsIn[SONG][0].versions).toHaveLength(3));
  });

  it("is told to put old words back on their card by making that version current", () => {
    expect(SYSTEM_PROMPT).toContain('To put old words back on their card ("put my first edit back"), make that version current with lyrics_list');
  });

  it("is told when the card or version is not there, and changes nothing", async () => {
    const { bridge, provider, user } = await renderApp(
      [asks(listing("m1", { operation: "make_current", card: 9, version: 0 })), asks(makingCurrent("m2", 7)), says("Sorry.")],
      reopened,
    );
    await askClaude(user, "put the old one back", "Sorry.");

    expect(toolAnswer(provider.requests[1])).toMatchObject({ isError: true, content: expect.stringContaining("no lyrics card 9") });
    expect(toolAnswer(provider.requests[2])).toMatchObject({ isError: true, content: expect.stringContaining("no version 7") });
    expect(bridge.lyricsIn[SONG] ?? [editedTwice, keptAfterClearChat, newest]).toEqual([editedTwice, keptAfterClearChat, newest]);
  });

  it("is no undo step, as the user's Make current is not: it makes the same card the user's Make current makes", async () => {
    const byClaude = await renderApp([asks(makingCurrent("m1", 0)), says("Your original is back.")], reopened);
    await askClaude(byClaude.user, "put your original back", "Your original is back.");
    await waitFor(() => expect(byClaude.bridge.lyricsIn[SONG][0].versions).toHaveLength(3));
    const claudes = byClaude.bridge.lyricsIn[SONG][0];
    expect(toolAnswer(byClaude.provider.requests[1])!.content).toContain("not an undo step");
    cleanup();

    const byHand = await renderApp([], reopened);
    await openCard(byHand.user, "Night Line");
    await byHand.user.click(versionsListed()[0]);
    await byHand.user.click(within(list()).getByRole("button", { name: "Make current" }));
    await waitFor(() => expect(byHand.bridge.lyricsIn[SONG][0].versions).toHaveLength(3));
    const users = byHand.bridge.lyricsIn[SONG][0];

    const withoutTimes = (card: LyricsCard) => ({ ...card, versions: card.versions.map(({ lyrics }) => lyrics) });
    expect(withoutTimes(claudes)).toEqual(withoutTimes(users));
  });
});
