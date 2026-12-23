import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView, ProjectView, StressListTrouble } from "../bridge";
import type { ToolCall } from "../model/provider";
import { listNotice, newListNotStarted, newListStarted, SHOW_IN_FINDER, START_NEW_LIST } from "../model/wordStress/listHealth";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BEAT = project.ticksPerBeat;
const sung = (noteId: number, lyric: string, startTick: number): NoteView => ({ clipId: 1, noteId, trackId: 1, pitch: 64, startTick, durationTicks: BEAT, velocity: 100, lyric });
const aWordNoDictionaryKnows: ProjectView = { ...project, notes: [sung(1, "sky", 0), sung(2, "glimmerousish", BEAT)] };

const check: ToolCall = { id: "s1", name: "check_lyric_stress", input: { track: "Synth", start_bar: 0, end_bar: 0, language: "en", words: "sky glimmerousish" } };
const CLAUDE_KNOWS_THE_WORD = '{"glimmerousish": "1000"}';
const aCheckSaying = (reply: string): Script[] => [asks(check), says(CLAUDE_KNOWS_THE_WORD), says(reply)];
const aCheckWithTheWordKept = (reply: string): Script[] => [asks(check), says(reply)];

const FILE = "/Users/ada/Library/Application Support/com.saw.app/word-stresses.json";
const damaged: StressListTrouble = { cause: "damaged", why: "the file is damaged, or is not one SAW made", file: FILE, inFinder: FILE };
const newer: StressListTrouble = { cause: "newer", why: "a newer version of SAW wrote the file", file: FILE, inFinder: FILE };
const unwritable: StressListTrouble = { cause: "unwritable", why: "SAW is not allowed to change the file or its folder", file: FILE, inFinder: FILE };

async function renderApp(trouble: StressListTrouble | null, ...checks: Script[][]) {
  const bridge = createFakeBridge(aWordNoDictionaryKnows);
  bridge.wordStressListTrouble = trouble;
  const provider = createScriptedProvider(...checks.flat());
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  let asked = 0;
  const checkLyrics = async () => {
    asked += 1;
    await askClaude(user, `do my words sit right? (${asked})`, `Checked ${asked}.`);
  };
  return { bridge, user, checkLyrics };
}

const threeChecks = () => [aCheckSaying("Checked 1."), aCheckSaying("Checked 2."), aCheckSaying("Checked 3.")];

const notice = () => screen.queryByRole("alert")?.textContent ?? null;
const startNewList = () => screen.queryByRole("button", { name: START_NEW_LIST });
const showInFinder = () => screen.queryByRole("button", { name: SHOW_IN_FINDER });
const dismiss = (user: ReturnType<typeof userEvent.setup>) => user.click(screen.getByRole("button", { name: "Dismiss" }));

describe("a word-stress list SAW can't read", () => {
  it("says so once, then on the third lyric check in a row offers to start a new list", async () => {
    const { user, checkLyrics } = await renderApp(damaged, ...threeChecks());

    await checkLyrics();
    expect(notice()).toBe(listNotice(damaged, 1).words);
    expect(startNewList()).toBeNull();
    await dismiss(user);

    await checkLyrics();
    expect(notice()).toBeNull();

    await checkLyrics();
    expect(notice()).toBe(listNotice(damaged, 3).words);
    expect(startNewList()).not.toBeNull();
    expect(showInFinder()).toBeNull();
  });

  it("starts a new list when the button is pressed, says where the damaged file is kept, and the next check reads the new list", async () => {
    const { bridge, user, checkLyrics } = await renderApp(damaged, ...threeChecks(), aCheckSaying("Checked 4."), aCheckWithTheWordKept("Checked 5."));
    await checkLyrics();
    await checkLyrics();
    await checkLyrics();

    await user.click(startNewList()!);

    expect(bridge.startNewWordStressListCalls).toBe(1);
    await waitFor(() => expect(notice()).toBe(newListStarted("word-stresses.damaged-2026-12-23.json")));
    expect(startNewList()).toBeNull();
    await dismiss(user);
    await checkLyrics();
    expect(notice()).toBeNull();
    expect(bridge.wordStresses).toEqual({ en: { glimmerousish: "1000" } });
    await checkLyrics();
    expect(notice()).toBeNull();
  });

  it("offers the new list again on each failing check after the third, so a dismissed notice is not the last chance", async () => {
    const { user, checkLyrics } = await renderApp(damaged, ...threeChecks(), aCheckSaying("Checked 4."));
    await checkLyrics();
    await checkLyrics();
    await checkLyrics();
    await dismiss(user);

    await checkLyrics();

    expect(startNewList()).not.toBeNull();
  });

  it("takes the offer away when another notice takes its place", async () => {
    const { bridge, checkLyrics } = await renderApp(damaged, ...threeChecks());
    await checkLyrics();
    await checkLyrics();
    await checkLyrics();

    bridge.finishExport({ words: "Exported “Untitled.mid”.", inFinder: null });

    expect(await screen.findByText("Exported “Untitled.mid”.")).not.toBeNull();
    expect(startNewList()).toBeNull();
  });

  it("says why when the new list could not be started", async () => {
    const { bridge, user, checkLyrics } = await renderApp(damaged, ...threeChecks());
    bridge.startNewWordStressList = async () => {
      throw "SAW is not allowed to change the file or its folder";
    };
    await checkLyrics();
    await checkLyrics();
    await checkLyrics();

    await user.click(startNewList()!);

    await waitFor(() => expect(notice()).toBe(newListNotStarted("SAW is not allowed to change the file or its folder")));
  });

  it("changes nothing and says so when the list was put right by hand before the button is pressed", async () => {
    const { bridge, user, checkLyrics } = await renderApp(damaged, ...threeChecks());
    await checkLyrics();
    await checkLyrics();
    await checkLyrics();
    bridge.wordStressListTrouble = null;

    await user.click(startNewList()!);

    await waitFor(() => expect(notice()).toBe(newListStarted(null)));
    expect(startNewList()).toBeNull();
  });
});

describe("a word-stress list from a newer SAW", () => {
  it("says so and never offers to replace it", async () => {
    const { user, checkLyrics } = await renderApp(newer, ...threeChecks());

    await checkLyrics();
    expect(notice()).toBe(listNotice(newer, 1).words);
    expect(startNewList()).toBeNull();
    await dismiss(user);
    await checkLyrics();
    await checkLyrics();

    expect(notice()).toBe(listNotice(newer, 3).words);
    expect(startNewList()).toBeNull();
    expect(showInFinder()).toBeNull();
  });

  it("does not keep coming back after the third, as there is nothing to press", async () => {
    const { user, checkLyrics } = await renderApp(newer, ...threeChecks(), aCheckSaying("Checked 4."));
    await checkLyrics();
    await checkLyrics();
    await checkLyrics();
    await dismiss(user);

    await checkLyrics();

    expect(notice()).toBeNull();
  });
});

describe("a word-stress list that can't be written", () => {
  it("names the cause and the file on the third check in a row, with Show in Finder and no repair", async () => {
    const { bridge, user, checkLyrics } = await renderApp(unwritable, ...threeChecks());

    await checkLyrics();
    expect(notice()).toBe(listNotice(unwritable, 1).words);
    expect(showInFinder()).toBeNull();
    await checkLyrics();
    await checkLyrics();

    expect(notice()).toContain("SAW is not allowed to change the file or its folder");
    expect(notice()).toContain(FILE);
    expect(startNewList()).toBeNull();
    await user.click(showInFinder()!);
    expect(bridge.shownInFinder).toEqual([FILE]);
    expect(notice()).toBe(listNotice(unwritable, 3).words);
  });

  it("is not taken as put right by a check that had nothing to write", async () => {
    const CLAUDE_CANNOT_TELL = '{"glimmerousish": "?"}';
    const { checkLyrics } = await renderApp(unwritable, aCheckSaying("Checked 1."), [asks(check), says(CLAUDE_CANNOT_TELL), says("Checked 2.")]);
    await checkLyrics();
    expect(notice()).toBe(listNotice(unwritable, 1).words);

    await checkLyrics();

    expect(notice()).toBe(listNotice(unwritable, 1).words);
  });
});

describe("a success between failures", () => {
  it("resets the count, so the offer waits for three more in a row", async () => {
    const { bridge, checkLyrics } = await renderApp(
      damaged,
      ...threeChecks(),
      aCheckSaying("Checked 4."),
      aCheckSaying("Checked 5."),
      aCheckSaying("Checked 6."),
    );
    await checkLyrics();
    await checkLyrics();
    bridge.wordStressListTrouble = null;
    await checkLyrics();
    expect(notice()).toBeNull();

    bridge.wordStressListTrouble = damaged;
    await checkLyrics();
    await checkLyrics();
    expect(startNewList()).toBeNull();

    await checkLyrics();
    expect(startNewList()).not.toBeNull();
  });

  it("takes the list's own notice down", async () => {
    const { bridge, checkLyrics } = await renderApp(damaged, aCheckSaying("Checked 1."), aCheckSaying("Checked 2."));
    await checkLyrics();
    expect(notice()).toBe(listNotice(damaged, 1).words);

    bridge.wordStressListTrouble = null;
    await checkLyrics();

    expect(notice()).toBeNull();
  });
});
