import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { AiAppsView } from "../bridge";
import { createFakeBridge, FAKE_HELPER, NO_AI_APPS } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { claudeCodeLine, configSnippet } from "./connectLines";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

async function openThePage(apps: Partial<AiAppsView> = {}, setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge();
  bridge.aiAppsNow = { ...NO_AI_APPS, ...apps };
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const page = await screen.findByRole("dialog", { name: "Settings" });
  const user = userEvent.setup();
  await user.click(within(page).getByRole("tab", { name: "AI Apps" }));
  await within(page).findByRole("checkbox", { name: "Let AI Apps Connect" });
  return { bridge, page, user };
}

const part = (page: HTMLElement, name: string) => within(page).getByRole("region", { name });

const codeIn = (region: HTMLElement) => region.querySelector("code")?.textContent;

describe("Settings' AI Apps pane", () => {
  it("opens from SAW ▸ Settings…", async () => {
    const { page } = await openThePage();

    expect(page).toBeTruthy();
  });

  it("shows the Claude Desktop install, the Claude Code line and the snippet, each with the helper's real path", async () => {
    const { page } = await openThePage();

    const desktop = part(page, "Claude Desktop");
    expect(within(desktop).getByRole("button", { name: "Install in Claude Desktop" })).toBeTruthy();
    expect(codeIn(desktop)).toBe(FAKE_HELPER);
    expect(codeIn(part(page, "Claude Code"))).toBe(claudeCodeLine(FAKE_HELPER));
    expect(codeIn(part(page, "Claude Code"))).toContain(FAKE_HELPER);
    expect(codeIn(part(page, "Cursor and other apps"))).toBe(configSnippet(FAKE_HELPER));
    expect(codeIn(part(page, "Cursor and other apps"))).toContain(FAKE_HELPER);
  });

  it("copies exactly the text shown, for each app", async () => {
    const { bridge, page, user } = await openThePage();

    await user.click(within(page).getByRole("button", { name: "Copy for Claude Code" }));
    await user.click(within(page).getByRole("button", { name: "Copy for Cursor and other apps" }));

    expect(bridge.copied).toEqual([codeIn(part(page, "Claude Code")), codeIn(part(page, "Cursor and other apps"))]);
    await waitFor(() => expect(within(page).getByRole("button", { name: "Copy for Claude Code" }).textContent).toBe("Copied"));
  });

  it("says so when the text could not be copied", async () => {
    const { page, user } = await openThePage({}, (bridge) => {
      bridge.copyText = () => Promise.reject(new Error("no clipboard"));
    });

    await user.click(within(page).getByRole("button", { name: "Copy for Claude Code" }));

    expect(await within(part(page, "Claude Code")).findByText(/SAW couldn't copy it/)).toBeTruthy();
  });

  it("installs in Claude Desktop and says what to do there", async () => {
    const { bridge, page, user } = await openThePage();

    await user.click(within(page).getByRole("button", { name: "Install in Claude Desktop" }));

    expect(bridge.installs).toBe(1);
    expect((await within(page).findByRole("status")).textContent).toBe("Claude Desktop is asking to install SAW: click Install there.");
  });

  it("shows why Claude Desktop could not install it", async () => {
    const { page, user } = await openThePage({}, (bridge) => {
      bridge.refuseInstall = "SAW's extension did not open in Claude Desktop.";
    });

    await user.click(within(page).getByRole("button", { name: "Install in Claude Desktop" }));

    expect((await within(part(page, "Claude Desktop")).findByRole("alert")).textContent).toBe(
      "SAW's extension did not open in Claude Desktop.",
    );
  });

  it("says the helper is missing, and offers no way to connect, when it is not in place", async () => {
    const { page } = await openThePage({ helper: { missing: "SAW's helper for AI apps is not in place yet." } });

    expect(within(page).getByRole("alert").textContent).toBe("SAW's helper for AI apps is not in place yet.");
    expect(within(page).queryByRole("region", { name: "Claude Desktop" })).toBeNull();
    expect(within(page).queryByRole("region", { name: "Claude Code" })).toBeNull();
  });

  it("holds the on-switch", async () => {
    const { page, user } = await openThePage();
    const theSwitch = within(page).getByRole<HTMLInputElement>("checkbox", { name: "Let AI Apps Connect" });
    expect(theSwitch.checked).toBe(false);

    await user.click(theSwitch);
    await waitFor(() => expect(theSwitch.checked).toBe(true));

    await user.click(theSwitch);
    await waitFor(() => expect(theSwitch.checked).toBe(false));
  });

  it("shows why AI apps cannot connect when switching on fails", async () => {
    const { page, user } = await openThePage({}, (bridge) => {
      bridge.refuseListening = "another copy of SAW is already letting AI apps in.";
    });
    const theSwitch = within(page).getByRole<HTMLInputElement>("checkbox", { name: "Let AI Apps Connect" });

    await user.click(theSwitch);

    expect((await within(page).findByRole("alert")).textContent).toBe("AI apps can't connect: another copy of SAW is already letting AI apps in.");
    expect(theSwitch.checked).toBe(false);
  });

  it("lists the apps allowed, marks the ones connected now, and takes one back", async () => {
    const apps = [
      { name: "Cursor", connected: true },
      { name: "Zed", connected: false },
    ];
    const { page, user } = await openThePage({ apps });
    const allowed = part(page, "Apps allowed");
    expect(within(allowed).getAllByRole("listitem").map((item) => item.querySelector("span")?.textContent)).toEqual(["Cursor (connected now)", "Zed"]);

    await user.click(within(allowed).getByRole("button", { name: "Take Back Cursor" }));

    await waitFor(() => expect(within(allowed).getAllByRole("listitem")).toHaveLength(1));
    expect(within(allowed).getAllByRole("listitem").map((item) => item.querySelector("span")?.textContent)).toEqual(["Zed"]);
  });

  it("says no app is allowed yet when none is", async () => {
    const { page } = await openThePage();

    expect(within(part(page, "Apps allowed")).getByText("No apps yet. SAW asks you the first time an app wants in.")).toBeTruthy();
  });

  it("says why when SAW could not change the switch or the list", async () => {
    const { page, user } = await openThePage({ apps: [{ name: "Zed", connected: false }] }, (bridge) => {
      bridge.takeBackAiApp = () => Promise.reject(new Error("SAW is busy."));
    });

    await user.click(within(page).getByRole("button", { name: "Take Back Zed" }));

    expect((await within(page).findByRole("alert")).textContent).toBe("SAW is busy.");
  });

  it("does not open over the New dialog", async () => {
    const { bridge, user } = await openThePage();
    await user.click(screen.getByRole("button", { name: "Done" }));

    act(() => bridge.chooseFromFileMenu("new"));
    await screen.findByRole("dialog", { name: "New project" });
    act(() => bridge.chooseSettingsFromMenu());

    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });

  it("keeps up with apps connecting and being allowed while it is open", async () => {
    const { bridge, page } = await openThePage();

    act(() => bridge.aiAppsChange({ ...NO_AI_APPS, on: true, apps: [{ name: "Claude Desktop", connected: true }] }));

    expect(within(part(page, "Apps allowed")).getByText("Claude Desktop (connected now)")).toBeTruthy();
    expect(within(page).getByRole<HTMLInputElement>("checkbox", { name: "Let AI Apps Connect" }).checked).toBe(true);
  });

  it("closes with Done or Escape, and keeps the app's keys from the song while open", async () => {
    const { bridge, user } = await openThePage();

    await user.keyboard("{Meta>}s{/Meta}");
    expect(bridge.saveCalls).toEqual([]);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();

    act(() => bridge.chooseSettingsFromMenu());
    await user.click(await screen.findByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });
});
