import { act, cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import type { FileMenuItem, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { shownAsEdited, shownName } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { STILL_EXPORTING_AFTER_MS } from "./useExportNotice";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider, says, type Script } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function renderApp(open: ProjectView = project, scripts: Script[] = []) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const choose = (item: FileMenuItem) => act(async () => bridge.chooseFromFileMenu(item));
  return { bridge, provider, choose, user: userEvent.setup() };
}

const newDialog = () => screen.queryByRole("dialog", { name: "New project" });
const unsavedPrompt = () => screen.queryByRole("alertdialog", { name: "Unsaved changes" });
const notice = () => screen.queryByRole("alert")?.textContent ?? null;

describe("the header", () => {
  it("no longer holds the file buttons, the project's name or an unsaved marker", async () => {
    await renderApp({ ...project, unsaved: true });

    for (const name of ["New", "Open", "Save", "Save As"]) {
      expect(screen.queryByRole("button", { name })).toBeNull();
    }
    const [appHeader] = screen.getAllByRole("banner");
    expect(appHeader.textContent).not.toContain("Untitled");
    expect(appHeader.textContent).not.toContain("Edited");
  });

  it("leaves the name and the unsaved state to the title", async () => {
    const { bridge } = await renderApp({ ...project, unsaved: true });

    expect(bridge.titles.at(-1)).toBe("Untitled — Edited");
    expect([shownName(), shownAsEdited()]).toEqual(["Untitled", true]);
  });
});

describe("choosing from the File menu", () => {
  it("New opens the New project dialog", async () => {
    const { choose } = await renderApp();

    await choose("new");

    expect(newDialog()).not.toBeNull();
  });

  it("Open asks which project and shows the one picked", async () => {
    const { bridge, choose } = await renderApp();
    bridge.pickedInOpenPanel = { name: "Waltz", project: { ...project, tempoBpm: 95 } };

    await choose("open");

    expect(bridge.openCalls).toBe(1);
    await waitFor(() => expect(shownName()).toBe("Waltz"));
  });

  it("Save saves, asking where the first time; Save As always asks", async () => {
    const { bridge, choose } = await renderApp();

    await choose("save");
    await choose("saveAs");

    const asksWhereOnlyIfNeverSaved = false;
    const alwaysAsksWhere = true;
    expect(bridge.saveCalls).toEqual([asksWhereOnlyIfNeverSaved, alwaysAsksWhere]);
    await waitFor(() => expect(shownName()).toBe("My Song"));
  });

  it("New and Open ask about unsaved changes first, as the shortcuts do", async () => {
    const { bridge, choose, user } = await renderApp({ ...project, unsaved: true });

    await choose("open");

    expect(unsavedPrompt()).not.toBeNull();
    expect(bridge.openCalls).toBe(0);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await choose("new");
    expect(unsavedPrompt()).not.toBeNull();
    expect(newDialog()).toBeNull();
  });
});

const SHOWN = "/Music/Song Export/Song.mid";
const exported = (words: string) => ({ words, inFinder: SHOWN });
const onBass = { now: "Exporting to “Song Export”: “02 Bass.wav”, 3 of 5…", still: "Still exporting to “Song Export”, on “02 Bass.wav”, 3 of 5…" };
const onMix = { now: "Exporting to “Song Export”: “Song Mix.wav”, 5 of 5…", still: "Still exporting to “Song Export”, on “Song Mix.wav”, 5 of 5…" };
const showInFinder = () => screen.queryByRole("button", { name: "Show in Finder" });

describe("Export to Logic, from start to end", () => {
  it("says which file the export is on as it goes", async () => {
    const { bridge, choose } = await renderApp();
    bridge.noticeOnExport = "Exporting to “Song Export”…";
    await choose("exportToLogic");

    act(() => bridge.tellExportProgress(onBass));

    expect(notice()).toBe(onBass.now);
  });

  it("keeps the file it is on when that word comes before the exporting reply", async () => {
    const { bridge, choose } = await renderApp();
    bridge.progressBeforeReplying = onBass;

    await choose("exportToLogic");

    await waitFor(() => expect(bridge.exportCalls).toBe(1));
    expect(notice()).toBe(onBass.now);
  });

  it("says it is still working after a long while, and on which file", async () => {
    const { bridge, choose } = await renderApp();
    vi.useFakeTimers();
    await choose("exportToLogic");
    act(() => bridge.tellExportProgress(onBass));

    await act(async () => vi.advanceTimersByTime(STILL_EXPORTING_AFTER_MS - 1));
    expect(notice()).toBe(onBass.now);
    await act(async () => vi.advanceTimersByTime(1));
    expect(notice()).toBe(onBass.still);
    act(() => bridge.tellExportProgress(onMix));
    expect(notice()).toBe(onMix.still);
  });

  it("leaves a notice from something else in place of the file it is on", async () => {
    const { bridge, choose } = await renderApp();
    await choose("exportToLogic");
    act(() => bridge.stopPlugin({ strip: "track", track: 2, notice: "The plugin on “Keys” stopped." }));

    act(() => bridge.tellExportProgress(onBass));

    expect(notice()).toBe("The plugin on “Keys” stopped.");
  });

  it("starts afresh for a second export, without the first one's Show in Finder", async () => {
    const { bridge, choose } = await renderApp();
    vi.useFakeTimers();
    await choose("exportToLogic");
    act(() => bridge.finishExport(exported("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.")));

    bridge.noticeOnExport = "Exporting to “Song Export”…";
    await choose("exportToLogic");
    expect(notice()).toBe("Exporting to “Song Export”…");
    expect(showInFinder()).toBeNull();
    act(() => bridge.tellExportProgress(onBass));
    expect(notice()).toBe(onBass.now);
    await act(async () => vi.advanceTimersByTime(STILL_EXPORTING_AFTER_MS));
    expect(notice()).toBe(onBass.still);
    act(() => bridge.finishExport({ words: "Could not export “Song”: it could not be written: the disk is full", inFinder: null }));
    expect(notice()).toBe("Could not export “Song”: it could not be written: the disk is full");
    expect(showInFinder()).toBeNull();
  });

  it("does not cover another notice with the file it is on", async () => {
    const { bridge, choose, user } = await renderApp();
    await choose("exportToLogic");
    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    act(() => bridge.tellExportProgress(onBass));

    expect(notice()).toBeNull();
  });

  it("replaces the file it is on with the finished words, which stay and offer Show in Finder", async () => {
    const { bridge, choose, user } = await renderApp();
    vi.useFakeTimers();
    await choose("exportToLogic");
    act(() => bridge.tellExportProgress(onBass));

    act(() => bridge.finishExport(exported("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.")));
    await act(async () => vi.advanceTimersByTime(10 * STILL_EXPORTING_AFTER_MS));

    expect(notice()).toBe("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.");
    vi.useRealTimers();
    await user.click(showInFinder()!);
    expect(bridge.shownInFinder).toEqual([SHOWN]);
    expect(notice()).toBe("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.");
  });

  it("says why a failed export failed, with nothing to show in Finder", async () => {
    const { bridge, choose } = await renderApp();
    await choose("exportToLogic");
    act(() => bridge.tellExportProgress(onBass));

    act(() => bridge.finishExport({ words: "Could not export “Song”: the export stopped unexpectedly: the disk went away", inFinder: null }));

    expect(notice()).toBe("Could not export “Song”: the export stopped unexpectedly: the disk went away");
    expect(showInFinder()).toBeNull();
  });

  it("offers Show in Finder only while the finished words are on show", async () => {
    const { bridge, choose, user } = await renderApp();
    await choose("exportToLogic");
    act(() => bridge.finishExport(exported("Exported “Song.mid” and no stems to “Song Export”: drag them into Logic at bar 1.")));

    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(showInFinder()).toBeNull();
  });
});

describe("Export to Logic", () => {
  it("says it is exporting, then that it has finished, with the number of stems", async () => {
    const { bridge, choose } = await renderApp();
    bridge.noticeOnExport = "Exporting to “Song Export”…";

    await choose("exportToLogic");

    expect(bridge.exportCalls).toBe(1);
    await waitFor(() => expect(notice()).toBe("Exporting to “Song Export”…"));
    act(() => bridge.finishExport(exported("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.")));
    expect(notice()).toBe("Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.");
    expect(bridge.saveCalls).toEqual([]);
  });

  it("names the audio clip left silent by a missing file in the finished notice", async () => {
    const { bridge, choose } = await renderApp();
    const finished =
      "Exported “Song.mid” and 2 stems to “Song Export”: drag them into Logic at bar 1. The audio clip “Take 2” is silent in its stem: its file audio/Vox.wav is missing or cannot be read. Put it back in the project folder and export again.";

    await choose("exportToLogic");
    await waitFor(() => expect(bridge.exportCalls).toBe(1));
    act(() => bridge.finishExport(exported(finished)));

    expect(notice()).toBe(finished);
  });

  it("keeps the finished notice when the export finishes before the exporting reply arrives", async () => {
    const { bridge, choose } = await renderApp();
    bridge.finishedBeforeReplying = exported("Exported “Untitled.mid” and no stems to “Untitled Export”: drag them into Logic at bar 1.");

    await choose("exportToLogic");

    await waitFor(() => expect(bridge.exportCalls).toBe(1));
    expect(notice()).toBe("Exported “Untitled.mid” and no stems to “Untitled Export”: drag them into Logic at bar 1.");
  });

  it("shows why a second export is refused while one is under way", async () => {
    const { bridge, choose } = await renderApp();
    bridge.refuseExport = "An export is already under way; wait for it to finish.";

    await choose("exportToLogic");

    await waitFor(() => expect(notice()).toBe("An export is already under way; wait for it to finish."));
  });

  it("shows nothing when the panel is cancelled", async () => {
    const { bridge, choose } = await renderApp();
    bridge.noticeOnExport = null;

    await choose("exportToLogic");

    expect(bridge.exportCalls).toBe(1);
    expect(notice()).toBeNull();
  });

  it("says why when the export fails", async () => {
    const { bridge, choose } = await renderApp();
    bridge.refuseExport = "Could not export “Song”: it could not be written: the disk is full";

    await choose("exportToLogic");

    await waitFor(() => expect(notice()).toBe("Could not export “Song”: it could not be written: the disk is full"));
  });

  it("still exports while Claude is answering, as Save still saves", async () => {
    const { bridge, provider, choose, user } = await renderApp(project, [says("Done thinking.")]);
    provider.gate = new Promise<void>(() => {});
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await choose("exportToLogic");

    expect(bridge.exportCalls).toBe(1);
  });
});

describe("Export to Logic with tracks you can't hear", () => {
  const withTracks = (...tracks: ProjectView["tracks"]): ProjectView => ({ ...project, tracks });
  const question = () => screen.queryByRole("alertdialog", { name: /muted/ });

  it("asks nothing when every track is heard, and exports them all", async () => {
    const { bridge, choose } = await renderApp(withTracks(track(1, "Bass"), track(2, "Keys")));

    await choose("exportToLogic");

    expect(question()).toBeNull();
    expect(bridge.exportedSilent).toEqual([false]);
  });

  it("names the count of tracks you can't hear, a soloed-out one too, with Leave Out the default", async () => {
    const { bridge, choose, user } = await renderApp(
      withTracks(track(1, "Bass", { soloed: true }), track(2, "Keys", { muted: true }), track(3, "Pad"), track(4, "Kit", { soloed: true })),
    );

    await choose("exportToLogic");

    expect(question()?.textContent).toContain("2 tracks are muted. Export them too?");
    expect(bridge.exportCalls).toBe(0);
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Leave Out" }));
    await user.keyboard("{Enter}");
    expect(question()).toBeNull();
    expect(bridge.exportedSilent).toEqual([false]);
  });

  it("takes Escape as Leave Out, the answer that adds nothing to the export", async () => {
    const { bridge, choose, user } = await renderApp(withTracks(track(1, "Bass", { muted: true }), track(2, "Keys")));

    await choose("exportToLogic");
    await user.keyboard("{Escape}");

    expect(question()).toBeNull();
    expect(bridge.exportedSilent).toEqual([false]);
  });

  it("says it of one track alone, and Include exports every track", async () => {
    const { bridge, choose, user } = await renderApp(withTracks(track(1, "Bass", { muted: true }), track(2, "Keys")));

    await choose("exportToLogic");
    expect(question()?.textContent).toContain("1 track is muted. Export it too?");
    await user.click(screen.getByRole("button", { name: "Include" }));

    expect(question()).toBeNull();
    expect(bridge.exportedSilent).toEqual([true]);
  });
});

describe("Export Song as WAV", () => {
  const songWav = "/Music/SAW/Song.wav";
  const exportedWords = "Exported “Song.wav”: the whole song as you hear it.";

  it("says which file it is exporting, then that it has finished, offering Show in Finder", async () => {
    const { bridge, choose, user } = await renderApp();
    bridge.noticeOnSongWav = "Exporting “Song.wav”…";

    await choose("exportSongWav");

    expect(bridge.songWavCalls).toBe(1);
    await waitFor(() => expect(notice()).toBe("Exporting “Song.wav”…"));
    act(() => bridge.finishExport({ words: exportedWords, inFinder: songWav }));
    expect(notice()).toBe(exportedWords);
    await user.click(screen.getByRole("button", { name: "Show in Finder" }));
    expect(bridge.shownInFinder).toEqual([songWav]);
    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.exportCalls).toBe(0);
  });

  it("says it is still exporting after a long while", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { bridge, choose } = await renderApp();
    bridge.noticeOnSongWav = "Exporting “Song.wav”…";

    await choose("exportSongWav");
    act(() => bridge.tellExportProgress({ now: "Exporting “Song.wav”…", still: "Still exporting “Song.wav”…" }));
    await act(async () => vi.advanceTimersByTime(STILL_EXPORTING_AFTER_MS));

    expect(notice()).toBe("Still exporting “Song.wav”…");
  });

  it("asks nothing about tracks you can't hear: it leaves them out, as you hear the song", async () => {
    const { bridge, choose } = await renderApp({ ...project, tracks: [track(1, "Bass", { muted: true }), track(2, "Keys")] });

    await choose("exportSongWav");

    expect(screen.queryByRole("alertdialog", { name: /muted/ })).toBeNull();
    expect(bridge.songWavCalls).toBe(1);
  });

  it("shows why it is refused", async () => {
    const { bridge, choose } = await renderApp();
    bridge.refuseSongWav = "Every track in “Song” is muted or silenced by a solo, so its WAV would be silent; nothing was exported.";

    await choose("exportSongWav");

    await waitFor(() => expect(notice()).toBe("Every track in “Song” is muted or silenced by a solo, so its WAV would be silent; nothing was exported."));
  });

  it("shows nothing when the panel is cancelled", async () => {
    const { bridge, choose } = await renderApp();
    bridge.noticeOnSongWav = null;

    await choose("exportSongWav");

    expect(bridge.songWavCalls).toBe(1);
    expect(notice()).toBeNull();
  });
});

describe("File ▸ Revert to", () => {
  const backup = "2026-12-17 14.03.22";

  async function aSavedSongWithABackup() {
    const app = await renderApp();
    await app.choose("save");
    await waitFor(() => expect(shownName()).toBe("My Song"));
    app.bridge.backupsKept[backup] = {
      project: { ...project, tempoBpm: 95, unsaved: true },
      conversation: [{ from: "user", text: "slower, like before" }],
    };
    const chooseBackup = (name: string) => act(async () => app.bridge.chooseRevertToFromMenu(name));
    return { ...app, chooseBackup };
  }

  it("opens the backup chosen, under the song's own name, marked unsaved, with its conversation", async () => {
    const { bridge, chooseBackup } = await aSavedSongWithABackup();

    await chooseBackup(backup);

    expect(bridge.revertCalls).toEqual([backup]);
    await waitFor(() => expect(shownAsEdited()).toBe(true));
    expect(shownName()).toBe("My Song");
    expect(await screen.findByText("slower, like before")).toBeTruthy();
  });

  it("changes nothing when the revert is cancelled", async () => {
    const { bridge, chooseBackup } = await aSavedSongWithABackup();
    bridge.revertConfirmed = false;

    await chooseBackup(backup);

    expect(bridge.revertCalls).toEqual([backup]);
    expect(shownAsEdited()).toBe(false);
    expect(screen.queryByText("slower, like before")).toBeNull();
  });

  it("says why when the backup cannot be opened", async () => {
    const { chooseBackup } = await aSavedSongWithABackup();

    await chooseBackup("2020-01-01 00.00.00");

    await waitFor(() => expect(notice()).toMatch(/Could not revert/));
  });

  it("asks about unsaved changes first, as Open does, and reverts after Don't Save", async () => {
    const bridge = createFakeBridge({ ...project, unsaved: true });
    bridge.savedAs = "My Song";
    bridge.backupsKept[backup] = { project: { ...project, tempoBpm: 95, unsaved: true }, conversation: [] };
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    const user = userEvent.setup();

    await act(async () => bridge.chooseRevertToFromMenu(backup));

    expect(unsavedPrompt()).not.toBeNull();
    expect(bridge.revertCalls).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(bridge.revertCalls).toEqual([]);

    await act(async () => bridge.chooseRevertToFromMenu(backup));
    await user.click(screen.getByRole("button", { name: "Don't Save" }));

    await waitFor(() => expect(bridge.revertCalls).toEqual([backup]));
    expect(bridge.saveCalls).toEqual([]);
  });

  it("does nothing while a save is under way", async () => {
    const { bridge, choose, chooseBackup } = await aSavedSongWithABackup();
    let finish = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (finish = resolve));
    await choose("save");

    await chooseBackup(backup);

    expect(bridge.revertCalls).toEqual([]);
    await act(async () => finish());
  });

  it("waits while Claude is answering, and says why", async () => {
    const { bridge, provider, user, chooseBackup } = await aSavedSongWithABackup();
    provider.gate = new Promise<void>(() => {});
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await chooseBackup(backup);

    expect(bridge.revertCalls).toEqual([]);
    expect(notice()).toMatch(/Claude is answering/);
  });
});

describe("a File menu choice that cannot go ahead", () => {
  it("New and Open say why while Claude is answering, and once it has answered New goes ahead and the reason is gone; Save still saves", async () => {
    const { bridge, provider, choose, user } = await renderApp(project, [says("Done thinking.")]);
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await choose("new");
    expect(newDialog()).toBeNull();
    expect(notice()).toMatch(/Claude is answering/);
    await choose("open");
    expect(bridge.openCalls).toBe(0);
    await choose("save");
    expect(bridge.saveCalls).toEqual([false]);

    await act(async () => release());
    await screen.findByText("Done thinking.");
    await choose("new");
    expect(newDialog()).not.toBeNull();
    expect(notice()).toBeNull();
  });

  it("leaves a message that is already showing, such as a failed save, where it is", async () => {
    const { bridge, provider, choose, user } = await renderApp(project, [says("Done thinking.")]);
    bridge.refuseSave = "the disk is full";
    await choose("save");
    await waitFor(() => expect(notice()).toMatch(/the disk is full/));
    let release = () => {};
    provider.gate = new Promise<void>((resolve) => (release = resolve));
    await user.type(screen.getByLabelText("Ask Claude"), "hello{Enter}");

    await choose("new");
    expect(newDialog()).toBeNull();
    expect(notice()).toMatch(/the disk is full/);

    await act(async () => release());
    await screen.findByText("Done thinking.");
    expect(notice()).toMatch(/the disk is full/);
  });

  it("New does nothing while a save or open is under way, a file panel being up", async () => {
    const { bridge, choose } = await renderApp();
    let finish = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (finish = resolve));
    await choose("save");

    await choose("new");
    expect(newDialog()).toBeNull();

    await act(async () => finish());
    await choose("new");
    expect(newDialog()).not.toBeNull();
  });

  it("does nothing while the unsaved-changes prompt is up", async () => {
    const { bridge, choose } = await renderApp({ ...project, unsaved: true });
    await choose("new");
    expect(unsavedPrompt()).not.toBeNull();

    await choose("save");
    await choose("open");

    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.openCalls).toBe(0);
    expect(unsavedPrompt()).not.toBeNull();
  });

  it("does nothing while the New project dialog is up", async () => {
    const { bridge, choose } = await renderApp();
    await choose("new");

    await choose("open");
    await choose("save");

    expect(bridge.openCalls).toBe(0);
    expect(bridge.saveCalls).toEqual([]);
    expect(newDialog()).not.toBeNull();
  });
});
