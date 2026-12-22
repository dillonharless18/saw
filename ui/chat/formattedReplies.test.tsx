import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, says, stalls, type Script } from "../testing/scriptedProvider";
import { SONG_REVIEW } from "../testing/songReview";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
beforeEach(() => {
  Range.prototype.getBoundingClientRect = () => new DOMRect();
});
afterEach(cleanup);

const SONG = "Song";
const ASKED = "what would you change?";

async function renderApp(scripts: Script[], setUp: (bridge: ReturnType<typeof createFakeBridge>) => void = () => {}) {
  const bridge = createFakeBridge(project);
  bridge.savedAs = SONG;
  setUp(bridge);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
}

const replyShown = async () => (await screen.findByText("What I'd change")).closest<HTMLElement>(".reply-words")!;

function shape(reply: HTMLElement) {
  return {
    text: reply.textContent,
    bold: [...reply.querySelectorAll("strong")].map((bold) => bold.textContent),
    numbered: [...reply.querySelectorAll("ol > li")].map((item) => item.textContent),
    bulleted: [...reply.querySelectorAll("ul > li")].map((item) => item.textContent),
  };
}

const FINISHED_SHAPE = {
  bold: ["What I'd change", "The dembow barely varies.", "The bass never rests."],
  numbered: ["The dembow barely varies. The pattern is nearly identical for long stretches.", "The bass never rests. A gap before bar 5 would let the chorus land."],
  bulleted: [
    "The kick lands on every beat.",
    "The snares sit 3+3+2 sixteenths after beats 1 and 3, so the dembow is correct.",
    'The bass anticipates on the "and" of 2 and the "and" of 4. That is the right push for this style.',
  ],
};

describe("Claude's replies show their formatting", () => {
  it("draws a song review with a bold line, a numbered list with bold openings and a bulleted list, and no asterisks", async () => {
    const { user } = await renderApp([says(SONG_REVIEW)]);
    await ask(user, ASKED);

    const reply = await replyShown();
    expect(shape(reply)).toMatchObject(FINISHED_SHAPE);
    expect(reply.textContent).not.toContain("*");
  });

  it("looks the same while arriving, once finished, and in a reopened project's earlier conversation", async () => {
    const { user } = await renderApp([stalls(SONG_REVIEW)]);
    await ask(user, ASKED);
    const live = shape(await replyShown());
    cleanup();

    const finished = await renderApp([says(SONG_REVIEW)]);
    await ask(finished.user, ASKED);
    const done = shape(await replyShown());
    cleanup();

    await renderApp([], (bridge) => (bridge.chats[SONG] = [{ from: "user", text: ASKED }, { from: "claude", text: SONG_REVIEW }]));
    const reopened = shape(await replyShown());

    expect(live).toEqual(done);
    expect(reopened).toEqual(done);
  });

  it("shows the user's own words as they typed them", async () => {
    const { user } = await renderApp([says("Noted.")]);
    await ask(user, "make **this** louder");

    expect(await screen.findByText("make **this** louder")).toBeTruthy();
  });

  it("saves the reply and sends it back to Claude as the raw text", async () => {
    const { bridge, provider, user } = await renderApp([says(SONG_REVIEW), says("Sure.")]);
    await ask(user, ASKED);
    await replyShown();
    await ask(user, "and the bass?");
    await screen.findByText("Sure.");

    await waitFor(() => expect(bridge.chats[SONG]?.[1]).toEqual({ from: "claude", text: SONG_REVIEW }));
    expect(JSON.stringify(provider.requests[1]!.messages)).toContain(JSON.stringify(SONG_REVIEW));
  });

  it("quotes chosen words from a formatted reply without the marks", async () => {
    const { user } = await renderApp([says(SONG_REVIEW)]);
    await ask(user, ASKED);
    const reply = await replyShown();
    const opening = within(reply).getByText("The dembow barely varies.");
    const after = opening.nextSibling!;
    document.getSelection()!.setBaseAndExtent(opening.firstChild!, 4, after, " The pattern".length);
    fireEvent.mouseUp(reply);

    expect(document.getSelection()!.toString()).toBe("dembow barely varies. The pattern");
    await user.click(screen.getByRole("button", { name: "Reply" }));
    const quoted = screen.getByRole("group", { name: "Quoted in your message" });
    expect(within(quoted).getByText("dembow barely varies. The pattern").closest("blockquote")).not.toBeNull();
  });

  it("gives screen readers real lists and bold, and keeps announcing the live reply", async () => {
    const { user } = await renderApp([stalls(SONG_REVIEW)]);
    await ask(user, ASKED);
    const reply = await replyShown();

    expect(within(reply).getAllByRole("list")).toHaveLength(2);
    expect(within(reply).getAllByRole("listitem")).toHaveLength(5);
    expect(reply.closest("[aria-live='polite']")).not.toBeNull();
  });

  it("tells Claude bold and lists are drawn, and still asks for short replies", () => {
    const lastLine = SYSTEM_PROMPT.split("\n").at(-1)!;
    expect(lastLine).toContain("draws bold and lists");
    expect(lastLine).toContain("keep them short");
    expect(lastLine).not.toContain("markdown");
    expect(lastLine.length).toBeLessThanOrEqual("Your replies appear as plain text in a narrow side panel, so keep them short and do not use markdown formatting.".length);
  });
});
