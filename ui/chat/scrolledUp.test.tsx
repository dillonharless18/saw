import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ModelEvent } from "../model/provider";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const VIEW_HEIGHT = 50;
const PX_PER_CHARACTER = 4;

function held(): { release(): void; until: Promise<void> } {
  let release = () => {};
  const until = new Promise<void>((resolve) => (release = resolve));
  return { release, until };
}

function heldThen(hold: Promise<void>, events: ModelEvent[]): Script {
  return async function* () {
    await hold;
    yield* events;
  };
}

function givenALayout(list: HTMLElement) {
  let top = 0;
  const height = () => (list.textContent?.length ?? 0) * PX_PER_CHARACTER;
  const lowest = () => Math.max(0, height() - VIEW_HEIGHT);
  Object.defineProperty(list, "clientHeight", {
    configurable: true,
    get: () => VIEW_HEIGHT,
  });
  Object.defineProperty(list, "scrollHeight", {
    configurable: true,
    get: height,
  });
  Object.defineProperty(list, "scrollTop", {
    configurable: true,
    get: () => Math.min(top, lowest()),
    set: (to: number) => {
      top = Math.min(Math.max(0, to), lowest());
    },
  });
  return {
    atTheBottom: () => list.scrollTop === lowest(),
    scrollTo(to: number) {
      list.scrollTop = to;
      fireEvent.scroll(list);
    },
  };
}

async function renderApp(...scripts: Script[]) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={createFakeBridge(project)} createProvider={() => provider} />);
  const list = document.querySelector<HTMLElement>(".chat-messages");
  if (!list) throw new Error("no chat list");
  return { layout: givenALayout(list), user: userEvent.setup() };
}

async function send(user: ReturnType<typeof userEvent.setup>, text: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${text}{Enter}`);
}

async function scrolledUpWhileClaudeAnswers() {
  const reply = held();
  const app = await renderApp(says("A first answer, long enough to scroll."), heldThen(reply.until, says("Two notes, a fifth apart.")));
  await send(app.user, "what is here?");
  await screen.findByText("A first answer, long enough to scroll.");
  await send(app.user, "and now?");
  app.layout.scrollTo(0);
  await act(async () => reply.release());
  await screen.findByText("Two notes, a fifth apart.");
  return app;
}

const newMessageButton = () => screen.queryByRole("button", { name: "New message ↓" });

describe("scrolled up, the chat stays put", () => {
  it("does not move when a streamed reply arrives, and shows New message ↓", async () => {
    const { layout } = await scrolledUpWhileClaudeAnswers();

    expect(layout.atTheBottom()).toBe(false);
    expect(document.querySelector(".chat-messages")?.scrollTop).toBe(0);
    expect(newMessageButton()).not.toBeNull();
  });

  it("scrolls to the bottom and hides the button when New message ↓ is clicked", async () => {
    const { layout, user } = await scrolledUpWhileClaudeAnswers();

    await user.click(await screen.findByRole("button", { name: "New message ↓" }));

    expect(layout.atTheBottom()).toBe(true);
    expect(newMessageButton()).toBeNull();
  });

  it("follows new text at the bottom, with no button", async () => {
    const reply = held();
    const { layout, user } = await renderApp(heldThen(reply.until, says("Two notes, a fifth apart, and a third above.")));
    await send(user, "what is here?");
    expect(layout.atTheBottom()).toBe(true);

    await act(async () => reply.release());
    await screen.findByText("Two notes, a fifth apart, and a third above.");

    expect(layout.atTheBottom()).toBe(true);
    expect(newMessageButton()).toBeNull();
  });

  it("scrolls to the bottom when a question is sent", async () => {
    const { layout, user } = await renderApp(says("A first answer, long enough to scroll."), says("Another answer."));
    await send(user, "what is here?");
    await screen.findByText("A first answer, long enough to scroll.");
    layout.scrollTo(0);

    await send(user, "and now?");

    await screen.findByText("and now?");
    await waitFor(() => expect(layout.atTheBottom()).toBe(true));
    expect(newMessageButton()).toBeNull();
  });
});
