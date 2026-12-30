import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { FileMenuItem, ProjectView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { shownAsEdited, shownName } from "../testing/projectTitle";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

async function renderApp(open: ProjectView = project, savedAs: string | null = "My Song") {
  const bridge = createFakeBridge(open);
  bridge.savedAs = savedAs;
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  const choose = (item: FileMenuItem) => act(async () => bridge.chooseFromFileMenu(item));
  return { bridge, choose, user: userEvent.setup() };
}

const keepSheet = () => screen.queryByRole("dialog", { name: "Keep This Version" });
const panel = () => screen.queryByRole("dialog", { name: "Kept Versions" });
const keptAs = (name: string, tempoBpm = 95) => ({
  id: `kept ${name}`,
  name,
  kept: "Dec 17, 2026 at 2:03:22 PM",
  state: "named" as const,
  project: { ...project, tempoBpm },
  conversation: [{ from: "user" as const, text: `said before ${name}` }],
});

describe("File ▸ Keep This Version…", () => {
  it("asks for a name and keeps the song under it, then shows it in Kept Versions", async () => {
    const { bridge, choose, user } = await renderApp();

    await choose("keepVersion");
    const name = within(keepSheet()!).getByRole("textbox", { name: "Name" });
    expect(document.activeElement).toBe(name);
    expect(within(keepSheet()!).getByRole("button", { name: "Keep" })).toHaveProperty("disabled", true);
    await user.type(name, "before the new chorus{Enter}");

    await waitFor(() => expect(keepSheet()).toBeNull());
    expect(bridge.versionsKept["My Song"]?.map((version) => version.name)).toEqual(["before the new chorus"]);
    await choose("keptVersions");
    expect(await within(panel()!).findByText("before the new chorus")).toBeTruthy();
    expect(within(panel()!).getByText("Dec 30, 2026 at 11:44:02 AM")).toBeTruthy();
  });

  it("says why a name is refused and keeps what was typed", async () => {
    const { bridge, choose, user } = await renderApp();
    bridge.versionsKept["My Song"] = [keptAs("Verse idea")];

    await choose("keepVersion");
    await user.type(within(keepSheet()!).getByRole("textbox", { name: "Name" }), "verse idea{Enter}");

    expect((await within(keepSheet()!).findByRole("alert")).textContent).toBe("A version called “Verse idea” is already kept.");
    expect(within(keepSheet()!).getByRole("textbox", { name: "Name" })).toHaveProperty("value", "verse idea");
    expect(bridge.versionsKept["My Song"]).toHaveLength(1);
  });

  it("on a song never saved asks to save first, then asks for the name", async () => {
    const { bridge, choose, user } = await renderApp(project, null);

    await choose("keepVersion");
    expect(keepSheet()).toBeNull();
    const asked = await screen.findByRole("alertdialog", { name: "Save the project first?" });
    expect(asked.textContent).toContain("Named versions are kept in the project's folder");
    await user.click(within(asked).getByRole("button", { name: "Save…" }));

    await waitFor(() => expect(keepSheet()).not.toBeNull());
    expect(bridge.saveCalls).toEqual([false]);
  });

  it("keeps nothing when Save first is cancelled", async () => {
    const { bridge, choose, user } = await renderApp(project, null);

    await choose("keepVersion");
    await user.click(await screen.findByRole("button", { name: "Cancel" }));

    expect(keepSheet()).toBeNull();
    expect(bridge.saveCalls).toEqual([]);
  });

  it("closes on Escape and keeps nothing", async () => {
    const { bridge, choose, user } = await renderApp();

    await choose("keepVersion");
    await user.keyboard("{Escape}");

    expect(keepSheet()).toBeNull();
    expect(bridge.versionsKept["My Song"] ?? []).toEqual([]);
  });

  it("waits while Claude is answering, and says why", async () => {
    const bridge = createFakeBridge(project);
    bridge.savedAs = "My Song";
    const provider = createScriptedProvider();
    provider.gate = new Promise<void>(() => {});
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    await userEvent.setup().type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await act(async () => bridge.chooseFromFileMenu("keepVersion"));

    expect(keepSheet()).toBeNull();
    expect(screen.getByRole("alert").textContent).toMatch(/before keeping a version/);
  });
});

describe("File ▸ Kept Versions…", () => {
  async function withTwoKept() {
    const app = await renderApp();
    app.bridge.versionsKept["My Song"] = [keptAs("second"), keptAs("first", 90)];
    await app.choose("keptVersions");
    await within(panel()!).findByText("second");
    return app;
  }

  it("lists each version newest first by name and date, every control named", async () => {
    await withTwoKept();

    const rows = within(within(panel()!).getByRole("list", { name: "Kept Versions" })).getAllByRole("listitem");
    expect(rows.map((row) => row.querySelector("strong")?.textContent)).toEqual(["second", "first"]);
    for (const name of ["Open “second”", "Rename “second”", "Delete “second”…", "Close Kept Versions"]) {
      expect(within(panel()!).getByRole("button", { name })).toBeTruthy();
    }
  });

  it("opens a version as Revert To does: unsaved, under the song's name, with its conversation", async () => {
    const { bridge, user } = await withTwoKept();

    await user.click(within(panel()!).getByRole("button", { name: "Open “first”" }));

    expect(panel()).toBeNull();
    await waitFor(() => expect(bridge.openVersionCalls).toEqual(["kept first"]));
    await waitFor(() => expect(shownAsEdited()).toBe(true));
    expect(shownName()).toBe("My Song");
    expect(await screen.findByText("said before first")).toBeTruthy();
  });

  it("asks about unsaved changes first, as Open does", async () => {
    const { bridge, choose, user } = await renderApp({ ...project, unsaved: true });
    bridge.versionsKept["My Song"] = [keptAs("first")];
    await choose("keptVersions");

    await user.click(await within(panel()!).findByRole("button", { name: "Open “first”" }));

    expect(screen.getByRole("alertdialog", { name: "Unsaved changes" })).toBeTruthy();
    expect(bridge.openVersionCalls).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Don't Save" }));
    await waitFor(() => expect(bridge.openVersionCalls).toEqual(["kept first"]));
  });

  it("renames a version in place, by keyboard", async () => {
    const { bridge, user } = await withTwoKept();

    await user.click(within(panel()!).getByRole("button", { name: "Rename “first”" }));
    const name = within(panel()!).getByRole("textbox", { name: "New name for “first”" });
    expect(document.activeElement).toBe(name);
    await user.keyboard("first draft{Enter}");

    expect(await within(panel()!).findByText("first draft")).toBeTruthy();
    await waitFor(() => expect(document.activeElement).toBe(within(panel()!).getByRole("button", { name: "Rename “first draft”" })));
    expect(bridge.versionsKept["My Song"]?.map((version) => version.name)).toEqual(["second", "first draft"]);
  });

  it("Escape while renaming goes back to the list and changes nothing; Escape again closes", async () => {
    const { bridge, user } = await withTwoKept();

    await user.click(within(panel()!).getByRole("button", { name: "Rename “first”" }));
    await user.keyboard("x{Escape}");

    expect(within(panel()!).getByText("first")).toBeTruthy();
    expect(bridge.versionsKept["My Song"]?.[1]?.name).toBe("first");
    expect(document.activeElement).toBe(within(panel()!).getByRole("button", { name: "Rename “first”" }));
    await user.keyboard("{Escape}");
    expect(panel()).toBeNull();
  });

  it("asks before deleting, with Cancel the default, so Return keeps the version", async () => {
    const { bridge, user } = await withTwoKept();

    await user.click(within(panel()!).getByRole("button", { name: "Delete “first”…" }));
    const asked = within(panel()!).getByRole("alertdialog", { name: "Delete the version “first”?" });
    expect(document.activeElement).toBe(within(asked).getByRole("button", { name: "Cancel" }));
    expect(within(asked).getByRole("button", { name: "Delete Version" }).className).not.toContain("primary");
    await user.keyboard("{Enter}");

    expect(within(panel()!).queryByRole("alertdialog")).toBeNull();
    expect(bridge.versionsKept["My Song"]).toHaveLength(2);
    expect(document.activeElement).toBe(within(panel()!).getByRole("button", { name: "Delete “first”…" }));
  });

  it("deletes the version only when Delete Version is pressed", async () => {
    const { bridge, user } = await withTwoKept();

    await user.click(within(panel()!).getByRole("button", { name: "Delete “first”…" }));
    await user.click(within(panel()!).getByRole("button", { name: "Delete Version" }));

    await waitFor(() => expect(within(panel()!).queryByText("first")).toBeNull());
    expect(bridge.versionsKept["My Song"]?.map((version) => version.name)).toEqual(["second"]);
  });

  it("shows a version that can't be read by its date, with Open and Rename off and Delete on", async () => {
    const { bridge, choose } = await renderApp();
    bridge.keptVersions = async () => [{ id: "a", name: null, kept: "Dec 17, 2026 at 2:03:22 PM", state: "damaged" }];

    await choose("keptVersions");

    expect(await within(panel()!).findByText("Can’t be read")).toBeTruthy();
    const called = "Can’t be read, Dec 17, 2026 at 2:03:22 PM";
    expect(within(panel()!).getByRole("button", { name: `Open “${called}”` })).toHaveProperty("disabled", true);
    expect(within(panel()!).getByRole("button", { name: `Rename “${called}”` })).toHaveProperty("disabled", true);
    expect(within(panel()!).getByRole("button", { name: `Delete “${called}”…` })).toHaveProperty("disabled", false);
  });

  it("on a song never saved says versions start once it is saved", async () => {
    const { choose } = await renderApp(project, null);

    await choose("keptVersions");

    expect(await within(panel()!).findByText(/once the song is saved/)).toBeTruthy();
  });
});
