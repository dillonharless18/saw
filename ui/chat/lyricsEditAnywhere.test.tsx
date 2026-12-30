import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { Lyrics, LyricsCard, SavedChatEntry } from "../bridge";
import type { ModelRequest } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { chooseFromChatMenu } from "../testing/chatMenu";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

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

const lastQuestion = (request: ModelRequest) => {
  const last = request.messages.at(-1);
  return last?.role === "user" ? last.text : "";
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
