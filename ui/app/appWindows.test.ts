import { describe, expect, it } from "vitest";

import { aDialogIsUp, aQuestionIsAsked, aSheetIsUp, fileMenuAnswers, sheetOpensFromTheMenu, theTakeQuestionWaits, type WindowsUp } from "./appWindows";

const NONE_UP: WindowsUp = {
  creating: false,
  inSettings: false,
  customizing: false,
  customizingStrip: false,
  savingLayout: false,
  inAbout: false,
  askingToLeave: false,
  askingToDiscard: false,
  askingToSaveFirst: false,
  askingToIncludeSilent: false,
  askingToApplyToTheTake: false,
  deepDialogUp: false,
};

const each = Object.keys(NONE_UP) as (keyof WindowsUp)[];
const withUp = (window: keyof WindowsUp): WindowsUp => ({ ...NONE_UP, [window]: true });

describe("which windows are up over the project", () => {
  it("has no dialog up, a File menu that answers and no sheet up when nothing is raised", () => {
    expect(aDialogIsUp(NONE_UP)).toBe(false);
    expect(fileMenuAnswers(NONE_UP)).toBe(true);
    expect(aSheetIsUp(NONE_UP)).toBe(false);
  });

  it.each(each)("counts %s as a dialog up", (window) => {
    expect(aDialogIsUp(withUp(window))).toBe(true);
  });

  it.each(["inSettings", "customizing", "customizingStrip", "savingLayout", "inAbout", "askingToApplyToTheTake"] as const)("counts %s as a sheet up", (window) => {
    expect(aSheetIsUp(withUp(window))).toBe(true);
  });

  it.each(["creating", "askingToLeave", "askingToDiscard", "askingToSaveFirst", "askingToIncludeSilent", "deepDialogUp"] as const)("counts %s as no sheet", (window) => {
    expect(aSheetIsUp(withUp(window))).toBe(false);
  });

  it.each(["creating", "inSettings", "customizing", "customizingStrip", "savingLayout", "inAbout", "askingToLeave", "askingToDiscard", "askingToApplyToTheTake", "deepDialogUp"] as const)("keeps the File menu quiet while %s", (window) => {
    expect(fileMenuAnswers(withUp(window))).toBe(false);
  });

  it.each(["askingToSaveFirst", "askingToIncludeSilent"] as const)("lets the File menu answer while %s", (window) => {
    expect(fileMenuAnswers(withUp(window))).toBe(true);
  });

  it.each(["askingToLeave", "askingToDiscard", "askingToSaveFirst", "askingToIncludeSilent", "askingToApplyToTheTake"] as const)("counts %s as a question asked over any dialog drawn deep in the page", (window) => {
    expect(aQuestionIsAsked(withUp(window))).toBe(true);
  });

  it.each(["creating", "inSettings", "customizing", "customizingStrip", "savingLayout", "inAbout", "deepDialogUp"] as const)("counts %s as no question", (window) => {
    expect(aQuestionIsAsked(withUp(window))).toBe(false);
  });

  it.each(["askingToLeave", "askingToDiscard", "askingToSaveFirst", "askingToIncludeSilent"] as const)("keeps the take's question waiting while %s", (window) => {
    expect(theTakeQuestionWaits(withUp(window))).toBe(true);
  });

  it("lets the take's question be asked when no other question is", () => {
    expect(theTakeQuestionWaits(withUp("deepDialogUp"))).toBe(false);
  });
});

describe("whether a menu item may open a sheet", () => {
  it("opens one over the project when nothing is up", () => {
    expect(sheetOpensFromTheMenu(NONE_UP, false)).toBe(true);
  });

  it("opens none under the loading screen", () => {
    expect(sheetOpensFromTheMenu(NONE_UP, true)).toBe(false);
  });

  it.each(each)("opens none while %s", (window) => {
    expect(sheetOpensFromTheMenu(withUp(window), false)).toBe(false);
  });
});
