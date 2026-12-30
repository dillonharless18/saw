import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { Lyrics, LyricsCard, SavedChatEntry } from "../bridge";
import { cardOf } from "../model/lyrics";
import type { ModelRequest, ToolCall } from "../model/provider";
import { letTheAppRunItsEffects } from "../testing/appEffects";
import { askClaude, claudeHasAnswered } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, high, onHigh, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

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
    { name: "Verse", lines: ["Late train home", "Window light"] },
    { name: "Chorus", lines: ["Hold on", "Hold on"] },
  ],
};
const punchier: Lyrics = { ...nightLine, sections: [nightLine.sections[0], { name: "Chorus", lines: ["HOLD ON"] }] };

const proposing = (lyrics: Lyrics, id = "l1"): ToolCall => ({ id, name: "propose_lyrics", input: { ...lyrics, written_by: "claude" } });

const chatPanel = () => screen.getByRole("complementary", { name: "Chat" });
const lyricsCards = () => screen.queryAllByRole("group", { name: "Lyrics" });
const box = (card: HTMLElement, section: string) => within(card).getByRole("textbox", { name: section }) as HTMLTextAreaElement;
const theirs = (card: HTMLElement) => within(card).queryByRole("button", { name: "Claude's" });
const yours = (card: HTMLElement) => within(card).queryByRole("button", { name: "Yours" });
const lastQuestion = (request: ModelRequest) => {
  const last = request.messages.at(-1);
  return last?.role === "user" ? last.text : "";
};

async function askForLyrics(user: ReturnType<typeof userEvent.setup>) {
  await askClaude(user, "write a verse and chorus", "Here are some words.");
  return (await screen.findAllByRole("group", { name: "Lyrics" }))[0];
}

async function editTheChorus(user: ReturnType<typeof userEvent.setup>, card: HTMLElement) {
  await user.type(box(card, "Chorus"), " tonight");
}

describe("asking Claude for lyrics", () => {
  it("gives a lyrics card with the title and each section's lines, not the lyrics as plain text", async () => {
    const { provider, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);

    expect((within(card).getByRole("textbox", { name: "Title" }) as HTMLInputElement).value).toBe("Night Line");
    expect(box(card, "Verse").value).toBe("Late train home\nWindow light");
    expect(box(card, "Chorus").value).toBe("Hold on\nHold on");
    const shownAnywhere = screen.queryAllByText(/Late train home/);
    expect(shownAnywhere.length).toBeGreaterThan(0);
    for (const shown of shownAnywhere) expect(card.contains(shown)).toBe(true);
    expect(provider.requests[0].tools.map((tool) => tool.name)).toContain("propose_lyrics");
  });

  it("tells Claude when its lyrics are not as the tool asks, and shows no card", async () => {
    const { provider, user } = await renderApp([asks(proposing({ title: "Empty", sections: [] })), says("Sorry.")]);
    await askClaude(user, "write a verse", "Sorry.");

    const results = provider.requests[1].messages.at(-1);
    expect(results?.role === "toolResults" && results.results[0].isError).toBe(true);
    expect(lyricsCards()).toEqual([]);
  });
});

describe("editing a lyrics card", () => {
  it("keeps a line edited in the card", async () => {
    const { user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);

    await editTheChorus(user, card);

    expect(box(card, "Chorus").value).toBe("Hold on\nHold on tonight");
  });

  it("shows no Yours / Claude's switch on a card that has not been edited", async () => {
    const { user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);

    expect(theirs(card)).toBeNull();
    expect(yours(card)).toBeNull();
  });

  it("switches to Claude's original, read-only, and back to yours with the edit kept", async () => {
    const { user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);
    await editTheChorus(user, card);

    await user.click(theirs(card)!);
    expect(within(card).queryAllByRole("textbox")).toEqual([]);
    expect(card.textContent).toContain("Hold on");
    expect(card.textContent).not.toContain("tonight");
    expect(theirs(card)!.getAttribute("aria-pressed")).toBe("true");

    await user.click(yours(card)!);
    expect(box(card, "Chorus").value).toBe("Hold on\nHold on tonight");
    expect(yours(card)!.getAttribute("aria-pressed")).toBe("true");
  });
});

describe("asking Claude to revise lyrics", () => {
  it("gives a new card and leaves the old one, with its edit, in the thread", async () => {
    const { user } = await renderApp([
      asks(proposing(nightLine)),
      says("Here are some words."),
      asks(proposing(punchier, "l2")),
      says("Punchier now."),
    ]);
    const first = await askForLyrics(user);
    await editTheChorus(user, first);

    await askClaude(user, "make the chorus punchier", "Punchier now.");

    const [old, revised] = lyricsCards();
    expect(box(old, "Chorus").value).toBe("Hold on\nHold on tonight");
    expect(theirs(old)).toBeTruthy();
    expect(box(revised, "Chorus").value).toBe("HOLD ON");
    expect(theirs(revised)).toBeNull();
  });
});

const editedChorus: Lyrics = { ...nightLine, sections: [nightLine.sections[0], { name: "Chorus", lines: ["Hold on", "Hold on tonight"] }] };

describe("lyrics saved with the chat", () => {
  it("saves each card with Claude's words and the user's edits", async () => {
    const { bridge, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);
    await waitFor(() => expect(bridge.chats[SONG]?.[1].lyrics).toEqual([1]));
    expect(bridge.lyricsIn[SONG]).toMatchObject([{ id: 1, claudes: nightLine, yours: nightLine }]);

    await editTheChorus(user, card);

    await waitFor(() => expect(bridge.lyricsIn[SONG]).toMatchObject([{ id: 1, claudes: nightLine, yours: editedChorus }]));
  });

  const earlier: SavedChatEntry[] = [
    { from: "user", text: "write a verse and chorus" },
    { from: "claude", text: "Here are some words.", lyrics: [1] },
  ];
  const keptEarlier: LyricsCard[] = [{ ...cardOf(1, 0, nightLine), yours: editedChorus }];
  const reopened = (fake: Fake) => {
    fake.chats[SONG] = earlier;
    fake.lyricsIn[SONG] = keptEarlier;
  };

  it("reopens a card with the user's edits, Claude's original a switch away, and still editable", async () => {
    const { bridge, user } = await renderApp([], reopened);
    const [card] = await screen.findAllByRole("group", { name: "Lyrics" });
    expect(box(card, "Chorus").value).toBe("Hold on\nHold on tonight");

    await user.click(theirs(card)!);
    expect(card.textContent).not.toContain("tonight");
    await user.click(yours(card)!);

    await user.type(box(card, "Verse"), "s");
    await waitFor(() => expect(bridge.lyricsIn[SONG][0].yours.sections[0].lines).toEqual(["Late train home", "Window lights"]));
    expect(bridge.lyricsIn[SONG][0].claudes).toEqual(nightLine);
  });

  it("numbers a card Claude shows before the saved chat has loaded after the saved cards, and saves them all", async () => {
    let release = () => {};
    const { bridge, provider, user } = await renderApp([asks(proposing(punchier)), says("Punchier now.")], (fake) => {
      reopened(fake);
      fake.chatLoadGate = new Promise<void>((resolve) => (release = resolve));
    });
    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("make the chorus punchier{Enter}");
    await letTheAppRunItsEffects();
    expect(provider.requests).toHaveLength(0);

    await act(async () => release());
    await screen.findByText("Punchier now.");
    await claudeHasAnswered();

    await waitFor(() => expect(bridge.lyricsIn[SONG]?.map((card) => card.id)).toEqual([1, 2]));
    expect(bridge.chats[SONG].at(-1)?.lyrics).toEqual([2]);
    expect(within(chatPanel()).queryByRole("alert")).toBeNull();
    expect(lastQuestion(provider.requests[0])).toContain("Hold on tonight");
  });

  it("lets the user stop a question still waiting for the saved chat to load", async () => {
    const { provider, user } = await renderApp([says("Never asked.")], (fake) => {
      reopened(fake);
      fake.chatLoadGate = new Promise<void>(() => {});
    });
    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("make the chorus punchier{Enter}");

    await user.click(within(chatPanel()).getByRole("button", { name: "Stop" }));

    await claudeHasAnswered();
    expect(provider.requests).toHaveLength(0);
  });

  it("gives Claude a reopened card as the user has it", async () => {
    const { provider, user } = await renderApp([says("Sure.")], reopened);
    await askClaude(user, "make the chorus punchier", "Sure.");

    expect(lastQuestion(provider.requests[0])).toContain("Hold on tonight");
  });
});

describe("what Claude reads about the lyrics", () => {
  it("is the user's edited lyrics, not its own original", async () => {
    const { provider, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words."), says("Punchier now.")]);
    const card = await askForLyrics(user);
    await editTheChorus(user, card);

    await askClaude(user, "make the chorus punchier", "Punchier now.");

    const asked = lastQuestion(provider.requests[2]);
    expect(asked).toContain("Hold on tonight");
    expect(asked).toContain("<project_context>");
    expect(asked.indexOf("Hold on tonight")).toBeLessThan(asked.indexOf("</project_context>"));
  });

  it("says nothing of lyrics while there are none", async () => {
    const { provider, user } = await renderApp([says("Two notes.")]);
    await askClaude(user, "what is here?", "Two notes.");

    expect(lastQuestion(provider.requests[0])).not.toMatch(/lyrics/i);
  });
});

describe("what Claude is told about lyrics", () => {
  it("is to give lyrics with propose_lyrics, to work from the user's version, and to revise with a new card", () => {
    expect(SYSTEM_PROMPT).toContain("When the user asks for lyrics, give them with the propose_lyrics tool, never as text in your reply");
    expect(SYSTEM_PROMPT).toContain("their edits included: that is the version to read, quote and work from, not the one you proposed");
    expect(SYSTEM_PROMPT).toContain("call propose_lyrics again with the whole revised lyrics, starting from the user's version");
  });

  it("is to put words on a melody with put_words_on_notes, and to change one word by writing the notes back, copying the lyrics it keeps", () => {
    expect(SYSTEM_PROMPT).toContain('a note\'s lyric ends its note line in double quotes, as in `3.1.000 C4 1/4 v100 "twin"`');
    expect(SYSTEM_PROMPT).toMatch(/put words on a melody[^.]*use put_words_on_notes with the words, one line of the song per line/);
    expect(SYSTEM_PROMPT).toContain("as the lyrics card's Put on notes does");
    expect(SYSTEM_PROMPT).toContain("for a melody you are proposing yourself (\"write a melody for these words\"), put each syllable in quotes on its notes in write_notes instead");
    expect(SYSTEM_PROMPT).toMatch(/to clear one, leave its quotes off/);
    expect(SYSTEM_PROMPT).toMatch(/copy the lyric of every note you write back unchanged, or it is cleared/);
  });

  it("knows a track goes to a singer as one MIDI file with its lyrics, from the track's menu or export_track, and the singer's window is the user's", () => {
    expect(SYSTEM_PROMPT).toContain("To hear the words sung, the track goes to a singer, a Synthesizer V or Vocaloid plugin, as one MIDI file carrying each note's lyric at the note's start");
    expect(SYSTEM_PROMPT).toContain("Export for Synthesizer V… or Export for Vocaloid… (Export Track as MIDI… for any other track) in the track's menu, or you call export_track");
    expect(SYSTEM_PROMPT).toContain("the steps left in the singer's own window, which the user, not you, works in");
  });

  it("offers propose_lyrics as a tool that changes nothing at once, with every field required", async () => {
    const { provider, user } = await renderApp([says("Two notes.")]);
    await askClaude(user, "what is here?", "Two notes.");

    const tool = offeredTool(provider.requests[0], "propose_lyrics");
    const schema = tool.inputSchema as { required: string[]; properties: { sections: { items: { required: string[] } } } };
    expect(tool.strict).toBe(false);
    expect(schema.required).toEqual(["title", "sections", "written_by"]);
    expect(schema.properties.sections.items.required).toEqual(["name", "lines"]);
  });
});

const putOnNotes = (card: HTMLElement) => within(card).getByRole("button", { name: "Put on notes" });

describe("putting a lyrics card's words on notes", () => {
  it("proposes the card's words, line by line, on every note of the track shown when nothing is selected", async () => {
    const { bridge, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);

    await user.click(putOnNotes(card));

    expect(bridge.putWordsCalls).toEqual([
      {
        notes: null,
        track: project.tracks[0].name,
        startBar: 1,
        endBar: project.lengthBars,
        words: "Late train home\nWindow light\nHold on\nHold on",
        summary: 'The words of "Night Line" on the melody.',
      },
    ]);
    expect(await screen.findByRole("group", { name: "Proposed change" })).toBeTruthy();
  });

  it("puts them on the selected notes when notes are selected", async () => {
    const { bridge, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);
    await click(screen.getByLabelText("Piano roll"), onHigh);

    await user.click(putOnNotes(card));

    expect(bridge.putWordsCalls[0]).toMatchObject({ notes: [ref(high)], track: null, startBar: null, endBar: null });
  });

  it("puts the version shown, Claude's when it is switched to", async () => {
    const { bridge, user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")]);
    const card = await askForLyrics(user);
    await editTheChorus(user, card);

    await user.click(theirs(card)!);
    await user.click(putOnNotes(card));

    expect(bridge.putWordsCalls[0].words).toBe("Late train home\nWindow light\nHold on\nHold on");
  });

  it("shows SAW's refusal under the card and proposes nothing", async () => {
    const { user } = await renderApp([asks(proposing(nightLine)), says("Here are some words.")], (bridge) => {
      bridge.refusePutWords = "nothing was proposed: there are no notes there to change";
    });
    const card = await askForLyrics(user);

    await user.click(putOnNotes(card));

    expect((await within(card).findByRole("status")).textContent).toBe("nothing was proposed: there are no notes there to change");
    expect(screen.queryAllByRole("group", { name: "Proposed change" })).toEqual([]);
  });
});

describe("Claude putting words on notes", () => {
  const putting = (input: Record<string, unknown>): ToolCall => ({ id: "p1", name: "put_words_on_notes", input });

  it("offers put_words_on_notes as a proposal, not strict, with every field required", async () => {
    const { provider, user } = await renderApp([says("Two notes.")]);
    await askClaude(user, "what is here?", "Two notes.");

    const tool = offeredTool(provider.requests[0], "put_words_on_notes");
    expect(tool.strict).toBe(false);
    expect(tool.inputSchema.required).toEqual(["target", "track", "start_bar", "end_bar", "words", "summary"]);
  });

  it("puts the words on a track's bars and opens the proposal", async () => {
    const asked = { target: "bars", track: "Synth", start_bar: 1, end_bar: 2, words: "twinkle twinkle\nlittle star", summary: "The first line sung." };
    const { bridge, user } = await renderApp([asks(putting(asked)), says("The words are on the melody.")]);

    await askClaude(user, "put twinkle twinkle on the melody", "The words are on the melody.");

    expect(bridge.putWordsCalls).toEqual([{ notes: null, track: "Synth", startBar: 1, endBar: 2, words: "twinkle twinkle\nlittle star", summary: "The first line sung." }]);
    expect(screen.getAllByRole("group", { name: "Proposed change" }).length).toBeGreaterThan(0);
  });

  it("is told when nothing is selected for the selection", async () => {
    const asked = { target: "selection", track: "", start_bar: 0, end_bar: 0, words: "la", summary: "La." };
    const { bridge, provider, user } = await renderApp([asks(putting(asked)), says("Nothing selected.")]);

    await askClaude(user, "sing la on these", "Nothing selected.");

    expect(bridge.putWordsCalls).toEqual([]);
    const results = provider.requests[1].messages.at(-1);
    expect(results?.role === "toolResults" && results.results[0].isError).toBe(true);
  });
});
