import { describe, expect, it } from "vitest";

import type { StressListCause, StressListTrouble } from "../../bridge";
import { healthAfter, listNotice, newListNotStarted, newListStarted, NO_TROUBLE_YET, noticeDue, START_NEW_LIST, type ListHealth, type ListSeen } from "./listHealth";

const FILE = "/Users/ada/Library/Application Support/com.saw.app/word-stresses.json";
const FOLDER = "/Users/ada/Library/Application Support/com.saw.app";

const damaged: StressListTrouble = { cause: "damaged", why: "the file is damaged, or is not one SAW made", file: FILE, inFinder: FILE };
const newer: StressListTrouble = { cause: "newer", why: "a newer version of SAW wrote the file", file: FILE, inFinder: FILE };
const unwritable: StressListTrouble = { cause: "unwritable", why: "the disk is full", file: FILE, inFinder: FOLDER };
const noFolder: StressListTrouble = { cause: "no_folder", why: "SAW cannot find its own folder", file: "", inFinder: null };

const WHAT_THE_LIST_IS = "SAW keeps a list of how Claude said to stress the words its dictionaries don't know, so a lyric check asks only once.";

const after = (...checks: ListSeen[]): ListHealth => checks.reduce(healthAfter, NO_TROUBLE_YET);
const inARowAfter = (...checks: ListSeen[]): [StressListCause | null, number] => {
  const { failing, inARow } = after(...checks);
  return [failing, inARow];
};

describe("what the notice says of a word-stress list in trouble", () => {
  it("says what the list is, what is wrong and that Claude is asked again, with no action before the third check in a row", () => {
    expect(listNotice(damaged, 1)).toEqual({
      words: `${WHAT_THE_LIST_IS} It can't read that list now: the file is damaged, or is not one SAW made. Until that's put right, each lyric check asks Claude again.`,
      action: null,
    });
    expect(listNotice(damaged, 2).action).toBeNull();
    expect(listNotice(unwritable, 2)).toEqual({
      words: `${WHAT_THE_LIST_IS} It can't save to that list now: the disk is full. Until that's put right, each lyric check asks Claude again.`,
      action: null,
    });
  });

  it("offers to start a new list for a damaged one from the third check in a row, and says what the button does", () => {
    const third = listNotice(damaged, 3);

    expect(third.action).toEqual({ type: "startNew" });
    expect(third.words).toBe(
      `${WHAT_THE_LIST_IS} It still can't read that list: the file is damaged, or is not one SAW made. “${START_NEW_LIST}” keeps that file under a new name, deletes nothing, and begins an empty list, which fills again as lyric checks ask Claude.`,
    );
    expect(listNotice(damaged, 7)).toEqual(third);
  });

  it("never offers to replace a newer SAW's list, however often it fails", () => {
    expect(listNotice(newer, 1)).toEqual({
      words: `${WHAT_THE_LIST_IS} It can't use that list now: a newer version of SAW wrote the file, and this one leaves it as it is. Until you update SAW, each lyric check asks Claude again.`,
      action: null,
    });
    expect(listNotice(newer, 3)).toEqual({
      words: `${WHAT_THE_LIST_IS} It still can't use that list: a newer version of SAW wrote the file, and this one leaves it as it is. Until you update SAW, each lyric check asks Claude again.`,
      action: null,
    });
  });

  it("names the cause and the file of a list that can't be written, with Show in Finder and no repair", () => {
    expect(listNotice(unwritable, 3)).toEqual({
      words: `${WHAT_THE_LIST_IS} It still can't save to that list: the disk is full. SAW can't put that right itself. The list is at ${FILE}, and each lyric check asks Claude again meanwhile.`,
      action: { type: "showInFinder", path: FOLDER },
    });
  });

  it("offers nothing to show when nothing of the list's place is there", () => {
    expect(listNotice({ ...unwritable, inFinder: null }, 3).action).toBeNull();
  });

  it("says SAW can't find its own folder and what to check, with no action", () => {
    expect(listNotice(noFolder, 1)).toEqual({
      words: `${WHAT_THE_LIST_IS} It can't find its own folder, where that list is kept. Check that SAW was opened from your own Mac account, then try again. Until then, each lyric check asks Claude again.`,
      action: null,
    });
    expect(listNotice(noFolder, 3).action).toBeNull();
    expect(listNotice(noFolder, 3).words).toContain("It still can't find its own folder");
  });
});

describe("how many checks in a row the list has failed", () => {
  it("counts the same cause up and starts again at a different one", () => {
    expect(inARowAfter(damaged, damaged, damaged)).toEqual(["damaged", 3]);
    expect(inARowAfter(damaged, damaged, unwritable)).toEqual(["unwritable", 1]);
  });

  it("is reset by any healthy check", () => {
    expect(inARowAfter(damaged, damaged, "read")).toEqual([null, 0]);
    expect(inARowAfter(damaged, damaged, "kept", damaged)).toEqual(["damaged", 1]);
    expect(inARowAfter(unwritable, unwritable, "kept")).toEqual([null, 0]);
  });

  it("is not reset for a list that can't be written by a check that only read it", () => {
    expect(inARowAfter(unwritable, unwritable, "read")).toEqual(["unwritable", 2]);
    expect(inARowAfter(unwritable, unwritable, "read", unwritable)).toEqual(["unwritable", 3]);
  });
});

describe("when the notice is due", () => {
  it("is due the first time a cause is met in the session, and not again for that cause until the third check in a row", () => {
    expect(noticeDue(NO_TROUBLE_YET, damaged)).toEqual(listNotice(damaged, 1));
    expect(noticeDue(after(damaged), damaged)).toBeNull();
    expect(noticeDue(after(damaged, damaged), damaged)).toEqual(listNotice(damaged, 3));
    expect(noticeDue(after(damaged, damaged, damaged), damaged)).toEqual(listNotice(damaged, 4));
  });

  it("is not due again for a cause already said, after a healthy check in between", () => {
    expect(noticeDue(after(damaged, "read"), damaged)).toBeNull();
    expect(noticeDue(after(damaged, damaged, "read", damaged), damaged)).toBeNull();
    expect(noticeDue(after(damaged, damaged, "read", damaged, damaged), damaged)).toEqual(listNotice(damaged, 3));
  });

  it("comes back on every failing check past the third while it has an action to offer", () => {
    expect(noticeDue(after(damaged, damaged, damaged, damaged), damaged)).toEqual(listNotice(damaged, 5));
    expect(noticeDue(after(unwritable, unwritable, unwritable), unwritable)).toEqual(listNotice(unwritable, 4));
  });

  it("comes back once, on the third, when there is nothing to press", () => {
    expect(noticeDue(after(newer, newer), newer)).toEqual(listNotice(newer, 3));
    expect(noticeDue(after(newer, newer, newer), newer)).toBeNull();
    expect(noticeDue(after(noFolder, noFolder, noFolder), noFolder)).toBeNull();
  });

  it("is due for a second cause the first time it is met", () => {
    expect(noticeDue(after(damaged, damaged), unwritable)).toEqual(listNotice(unwritable, 1));
  });
});

describe("what the notice says once Start a new list was pressed", () => {
  it("names the file the damaged list is kept as", () => {
    expect(newListStarted("word-stresses.damaged-2026-12-23.json")).toBe("SAW started a new list. The damaged file is kept beside it as word-stresses.damaged-2026-12-23.json.");
  });

  it("says nothing was changed when the list reads again", () => {
    expect(newListStarted(null)).toBe("SAW can read its list again, so nothing was changed.");
  });

  it("says why a new list was not started", () => {
    expect(newListNotStarted("a newer version of SAW wrote the file, so it is left as it is")).toBe("A new list was not started: a newer version of SAW wrote the file, so it is left as it is.");
  });
});
