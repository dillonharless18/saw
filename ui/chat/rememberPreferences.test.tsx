import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { dateOf } from "../model/preferences";
import type { ToolResult } from "../model/provider";
import { REMEMBER_SHOWN } from "../model/tools";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, toolNamesOffered, type Script } from "../testing/scriptedProvider";
import { SETTINGS_PANES } from "../settings/settingsPanes";
import { PREFERENCES_GUIDANCE, PREFERENCES_UNREADABLE, SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const SWUNG = { text: "Likes swung drums", added: "2026-12-14" };

const REMEMBER_SWUNG = { id: "r1", name: "remember", input: { fact: "Likes swung drums" } };

async function renderApp(setUp: (bridge: Fake) => void, ...scripts: Script[]) {
  const provider = createScriptedProvider(...scripts);
  const bridge = createFakeBridge(project);
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { provider, bridge, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string, answer: string) {
  await user.click(screen.getByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(answer);
}

function resultsSentBack(provider: ReturnType<typeof createScriptedProvider>, request: number): ToolResult[] {
  const sent = provider.requests[request].messages.at(-1);
  return sent?.role === "toolResults" ? sent.results : [];
}

describe("Claude and the preferences it remembers", () => {
  it("with the switch on, is sent every fact kept, with its date, and offered remember", async () => {
    const { provider, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
        fake.preferencesKept = [SWUNG];
      },
      says("Sure."),
    );

    await ask(user, "write me some drums", "Sure.");

    const { system } = provider.requests[0];
    expect(system.startsWith(SYSTEM_PROMPT)).toBe(true);
    expect(system).toContain(PREFERENCES_GUIDANCE);
    expect(system).toContain('<preferences>\n- 2026-12-14: "Likes swung drums"\n</preferences>');
    expect(toolNamesOffered(provider.requests[0])).toContain("remember");
  });

  it("with the switch on, is sent only the newest facts that fit in the cap, and told how many were left out", async () => {
    const many = Array.from({ length: 12 }, (_, at) => ({ text: `fact ${String(at).padStart(2, "0")} ${"x".repeat(190)}`, added: "2026-12-15" }));
    const { provider, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
        fake.preferencesKept = many;
      },
      says("Sure."),
    );

    await ask(user, "write me some drums", "Sure.");

    const { system } = provider.requests[0];
    expect(system).not.toContain("fact 02");
    expect(system).toContain("fact 03");
    expect(system).toContain("fact 11");
    expect(system).toContain("(3 older preferences are kept but not sent: the list is longer than you are given.)");
  });

  it("with the switch off, is sent no facts and not offered remember, though facts are kept", async () => {
    const { provider, user } = await renderApp(
      (fake) => {
        fake.preferencesKept = [SWUNG];
      },
      says("Sure."),
    );

    await ask(user, "write me some drums", "Sure.");

    expect(provider.requests[0].system).toBe(SYSTEM_PROMPT);
    expect(toolNamesOffered(provider.requests[0])).not.toContain("remember");
  });

  it("with the switch on and the file unreadable, is told so, sent no list and not offered remember", async () => {
    const { provider, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
        fake.preferencesRefused = "SAW cannot read the preferences Claude remembers. The file is left as it is.";
      },
      says("Sure."),
    );

    await ask(user, "write me some drums", "Sure.");

    expect(provider.requests[0].system).toBe(`${SYSTEM_PROMPT}\n\n${PREFERENCES_UNREADABLE}`);
    expect(toolNamesOffered(provider.requests[0])).not.toContain("remember");
  });

  it("points the user at the pane that says why they could not be read", () => {
    expect(SETTINGS_PANES).toContain("Claude's Memory");
    expect(PREFERENCES_UNREADABLE).toContain("Settings, Claude's Memory says why.");
  });

  it("reads the switch with each message, so turning it on reaches the next one", async () => {
    const { provider, bridge, user } = await renderApp(() => {}, says("Sure."), says("Got it."));
    await ask(user, "write me some drums", "Sure.");

    bridge.remembering = true;
    await ask(user, "and a bass", "Got it.");

    expect(toolNamesOffered(provider.requests[0])).not.toContain("remember");
    expect(toolNamesOffered(provider.requests[1])).toContain("remember");
  });

  it("proposes a fact as a card, and keeps it, dated today, only when the user accepts", async () => {
    const { provider, bridge, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
      },
      asks(REMEMBER_SWUNG),
      says("I'll keep that in mind."),
      says("Here are swung drums."),
    );

    await ask(user, "remember I like swung drums", "I'll keep that in mind.");

    expect(resultsSentBack(provider, 1)[0]).toMatchObject({ isError: false, content: REMEMBER_SHOWN });
    const card = screen.getByRole("group", { name: "Remember this?" });
    expect(card.textContent).toContain("Likes swung drums");
    expect(bridge.preferenceChanges).toEqual([]);

    await user.click(within(card).getByRole("button", { name: "Accept" }));

    expect(bridge.preferenceChanges).toEqual([{ action: "add", text: "Likes swung drums", added: dateOf(new Date()) }]);
    expect(await within(card).findByText("Remembered. Settings → Claude's Memory lists what Claude remembers.")).toBeTruthy();
    expect(within(card).queryByRole("button", { name: "Accept" })).toBeNull();

    await ask(user, "new project, write drums", "Here are swung drums.");
    expect(provider.requests[2].system).toContain('"Likes swung drums"');
  });

  it("keeps nothing when the user rejects the card", async () => {
    const { bridge, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
      },
      asks(REMEMBER_SWUNG),
      says("Noted."),
    );
    await ask(user, "I like swung drums", "Noted.");
    const card = screen.getByRole("group", { name: "Remember this?" });

    await user.click(within(card).getByRole("button", { name: "Reject" }));

    expect(within(card).getByText("Not remembered.")).toBeTruthy();
    expect(bridge.preferenceChanges).toEqual([]);
    expect(bridge.preferencesKept).toEqual([]);
  });

  it("says why on the card when the fact cannot be kept, and lets the user try again", async () => {
    const { bridge, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
      },
      asks(REMEMBER_SWUNG),
      says("Noted."),
    );
    await ask(user, "I like swung drums", "Noted.");
    const card = screen.getByRole("group", { name: "Remember this?" });
    bridge.preferencesRefused = "SAW cannot read the preferences Claude remembers. The file is left as it is.";

    await user.click(within(card).getByRole("button", { name: "Accept" }));

    expect((await within(card).findByRole("alert")).textContent).toBe("SAW cannot read the preferences Claude remembers. The file is left as it is.");
    bridge.preferencesRefused = null;
    await user.click(within(card).getByRole("button", { name: "Accept" }));
    await waitFor(() => expect(bridge.preferencesKept).toEqual([{ text: "Likes swung drums", added: dateOf(new Date()) }]));
  });

  it("keeps a fact accepted after the switch was turned off, since the user said yes to it", async () => {
    const { bridge, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
      },
      asks(REMEMBER_SWUNG),
      says("Noted."),
    );
    await ask(user, "I like swung drums", "Noted.");
    bridge.remembering = false;

    await user.click(within(screen.getByRole("group", { name: "Remember this?" })).getByRole("button", { name: "Accept" }));

    await waitFor(() => expect(bridge.preferencesKept).toEqual([{ text: "Likes swung drums", added: dateOf(new Date()) }]));
  });

  it("refuses a fact that is too long, so Claude can make it shorter, and shows no card", async () => {
    const { provider, user } = await renderApp(
      (fake) => {
        fake.remembering = true;
      },
      asks({ id: "r1", name: "remember", input: { fact: "x".repeat(201) } }),
      says("Let me shorten that."),
    );

    await ask(user, "remember all this", "Let me shorten that.");

    expect(resultsSentBack(provider, 1)[0].isError).toBe(true);
    expect(screen.queryByRole("group", { name: "Remember this?" })).toBeNull();
  });
});
