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
  return { bridge, window, user };
}

const SWITCH = "Cheaper Model for Small Jobs";

const theSwitch = (window: HTMLElement) => within(window).findByRole<HTMLInputElement>("checkbox", { name: SWITCH });

const lineOf = (input: HTMLElement) => document.getElementById(input.getAttribute("aria-describedby") ?? "")?.textContent;

describe("Claude: small jobs on a cheaper model", () => {
  it("is on when none is kept, under the model and effort, with one line saying which jobs and which model", async () => {
    const { window } = await openClaudePane();

    const on = await theSwitch(window);
    expect(on.checked).toBe(true);
    expect(lineOf(on)).toBe("Small jobs, such as looking up a word's stress or summarising an old chat, use a cheaper model (Claude Haiku 5.5).");
    const effort = within(window).getByRole("group", { name: "Effort" });
    expect(effort.compareDocumentPosition(on) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("shows the switch kept, and keeps it switched", async () => {
    const { bridge, window, user } = await openClaudePane((fake) => {
      fake.keptSmallJobsCheaper = false;
    });
    await waitFor(async () => expect((await theSwitch(window)).checked).toBe(false));

    await user.click(await theSwitch(window));

    await waitFor(() => expect(bridge.keptSmallJobsCheaper).toBe(true));
    await waitFor(async () => expect((await theSwitch(window)).checked).toBe(true));
  });

  it("says why the switch could not be kept and leaves it as it was", async () => {
    const { window, user } = await openClaudePane((fake) => {
      fake.smallJobsCheaperRefusal = "SAW could not keep this setting for the next launch: disk full";
    });

    await user.click(await theSwitch(window));

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect((await theSwitch(window)).checked).toBe(true);
  });
});
