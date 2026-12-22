import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

async function openClaudePane(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge();
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  const user = userEvent.setup();
  await user.click(within(window).getByRole("tab", { name: "Claude" }));
  await user.click(within(window).getByRole("tab", { name: "Memory" }));
  return { bridge, window, user };
}

const radio = (window: HTMLElement, name: string) => within(window).findByRole<HTMLInputElement>("radio", { name });

const lineOf = (input: HTMLElement) => document.getElementById(input.getAttribute("aria-describedby") ?? "")?.textContent;

const GROUP = "When a Project Reopens";

describe("Claude: what it remembers when a project reopens", () => {
  it("offers the whole conversation, a summary or nothing on the Claude pane's Memory tab, with Summary picked when none is kept", async () => {
    const { window } = await openClaudePane();

    const group = await within(window).findByRole("group", { name: GROUP });
    expect(within(group).getAllByRole("radio").map((each) => each.closest("label")?.textContent)).toEqual(["Whole conversation", "Summary", "Nothing"]);
    expect((await radio(window, "Summary")).checked).toBe(true);
    expect(within(window).getByRole("tabpanel", { name: "Memory" }).contains(group)).toBe(true);
  });

  it("says in a few words what each choice costs", async () => {
    const { window } = await openClaudePane();

    expect(lineOf(await radio(window, "Whole conversation"))).toContain("more on every message");
    expect(lineOf(await radio(window, "Summary"))).toContain("only the gist of the older part");
    expect(lineOf(await radio(window, "Nothing"))).toContain("forgets");
    const group = await within(window).findByRole("group", { name: GROUP });
    expect(document.getElementById(group.getAttribute("aria-describedby") ?? "")?.textContent).toContain("next time a project opens");
  });

  it("shows the choice kept, and keeps a choice picked", async () => {
    const { bridge, window, user } = await openClaudePane((fake) => {
      fake.keptChatOnReopen = "nothing";
    });
    expect((await radio(window, "Nothing")).checked).toBe(true);

    await user.click(await radio(window, "Whole conversation"));

    await waitFor(() => expect(bridge.keptChatOnReopen).toBe("whole"));
    expect((await radio(window, "Whole conversation")).checked).toBe(true);
  });

  it("says why a pick could not be kept and keeps the one before", async () => {
    const { window, user } = await openClaudePane((fake) => {
      fake.chatOnReopenRefusal = "SAW could not keep this setting for the next launch: disk full";
    });

    await user.click(await radio(window, "Nothing"));

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect((await radio(window, "Summary")).checked).toBe(true);
  });
});
