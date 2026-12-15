import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import type { ToolCall } from "../model/provider";
import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
beforeEach(() => {
  Range.prototype.getBoundingClientRect = () => new DOMRect();
});
afterEach(cleanup);

const writeCall: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", summary: "A test change." },
};

const ANSWER = "Two notes, a fifth apart. The chord is open, so a third would colour it.";

async function afterOneAnswer(...later: string[]) {
  const provider = createScriptedProvider(says(ANSWER), ...later.map((reply) => says(reply)));
  await renderLoaded(<App bridge={createFakeBridge(project)} createProvider={() => provider} />);
  const user = userEvent.setup();
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard("what is going on here?{Enter}");
  await screen.findByText(ANSWER);
  return { provider, user };
}

function select(part: string, inText: string) {
  const holder = screen.getByText(inText);
  const node = [...holder.childNodes].find((child) => child.nodeType === Node.TEXT_NODE && child.textContent?.includes(part))!;
  const start = node.textContent!.indexOf(part);
  document.getSelection()!.setBaseAndExtent(node, start, node, start + part.length);
  fireEvent.mouseUp(holder);
}

const quotedAboveTheBox = () => screen.queryByRole("group", { name: "Quoted in your message" });
const replyButton = () => screen.queryByRole("button", { name: "Reply" });
const box = () => screen.getByLabelText("Ask Claude") as HTMLTextAreaElement;

describe("replying to part of Claude's message", () => {
  it("offers Reply when text in Claude's message is selected, not in the user's own", async () => {
    await afterOneAnswer();

    select("going on", "what is going on here?");
    expect(replyButton()).toBeNull();

    select("a fifth apart", ANSWER);
    expect(replyButton()).not.toBeNull();
  });

  it("takes Reply away once the selection is gone", async () => {
    await afterOneAnswer();

    select("a fifth apart", ANSWER);
    act(() => {
      document.getSelection()!.removeAllRanges();
      document.dispatchEvent(new Event("selectionchange"));
    });

    expect(replyButton()).toBeNull();
  });

  it("quotes only Claude's words, not the steps or cards below them", async () => {
    const provider = createScriptedProvider(asks(writeCall), says(ANSWER));
    await renderLoaded(<App bridge={createFakeBridge(project)} createProvider={() => provider} />);
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("make this busier{Enter}");
    await screen.findByText(ANSWER);

    select("1 step", screen.getByText(/1 step/).textContent!);
    expect(replyButton()).toBeNull();
  });

  it("sends on Enter with only a quote above the box while a proposal is open, accepting nothing", async () => {
    const provider = createScriptedProvider(asks(writeCall), says(ANSWER), says("Here is why."));
    const bridge = createFakeBridge(project);
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("make this busier{Enter}");
    await screen.findByText(ANSWER);

    select("a fifth apart", ANSWER);
    await user.click(replyButton()!);
    await user.click(box());
    await user.keyboard("{Enter}");

    await screen.findByText("Here is why.");
    expect(bridge.acceptCalls).toEqual([]);
  });

  it("takes Reply away when the chat scrolls", async () => {
    await afterOneAnswer();

    select("a fifth apart", ANSWER);
    fireEvent.scroll(document.querySelector(".chat-messages")!);

    expect(replyButton()).toBeNull();
  });

  it("puts the selected text above the box as a quote, and × takes it away", async () => {
    const { user } = await afterOneAnswer();

    select("a fifth apart", ANSWER);
    await user.click(replyButton()!);

    const quoted = quotedAboveTheBox()!;
    expect(within(quoted).getByText("a fifth apart").closest("blockquote")).not.toBeNull();
    expect(replyButton()).toBeNull();

    await user.click(within(quoted).getByRole("button", { name: "Remove quote" }));
    expect(quotedAboveTheBox()).toBeNull();
  });

  it("sends several quotes in one message, each before the words written after it", async () => {
    const { provider, user } = await afterOneAnswer("Both answered.");

    select("a fifth apart", ANSWER);
    await user.click(replyButton()!);
    await user.click(box());
    await user.keyboard("why a fifth?");
    select("a third would colour it", ANSWER);
    await user.click(replyButton()!);

    expect(box().value).toBe("");
    const quoted = quotedAboveTheBox()!;
    expect([...quoted.querySelectorAll("blockquote, [data-written]")].map((part) => part.textContent)).toEqual([
      "a fifth apart",
      "why a fifth?",
      "a third would colour it",
    ]);

    await user.click(box());
    await user.keyboard("which third?{Enter}");
    await screen.findByText("Both answered.");

    expect(quotedAboveTheBox()).toBeNull();
    const sent = [...document.querySelectorAll(".chat-entry.from-user")].at(-1)!;
    expect([...sent.querySelectorAll("blockquote, [data-written]")].map((part) => part.textContent)).toEqual([
      "a fifth apart",
      "why a fifth?",
      "a third would colour it",
      "which third?",
    ]);
    const told = provider.requests[1].messages.at(-1);
    expect(told).toHaveProperty(
      "text",
      expect.stringContaining(
        [
          `<quote from="your earlier reply that begins: Two notes, a fifth apart. The chord is…">a fifth apart</quote>`,
          "why a fifth?",
          `<quote from="your earlier reply that begins: Two notes, a fifth apart. The chord is…">a third would colour it</quote>`,
          "which third?",
        ].join("\n\n"),
      ),
    );
  });

  it("sends a quote with no words of the user's own", async () => {
    const { provider, user } = await afterOneAnswer("It means the third is left out.");

    select("The chord is open", ANSWER);
    await user.click(replyButton()!);
    await user.click(box());
    await user.keyboard("{Enter}");
    await screen.findByText("It means the third is left out.");

    expect(provider.requests[1].messages.at(-1)).toHaveProperty("text", expect.stringContaining(">The chord is open</quote>"));
    expect(provider.requests[1].system).toContain("<quote from=");
  });
});
