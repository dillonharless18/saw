import { describe, expect, it } from "vitest";

import { aDialogIsUp, aSheetIsUp, fileMenuAnswers, type WindowsUp } from "./appWindows";

const NONE_UP: WindowsUp = {
  creating: false,
  inSettings: false,
  customizing: false,
  savingLayout: false,
  inAbout: false,
  askingToLeave: false,
  askingToDiscard: false,
  askingToSaveFirst: false,
  askingToIncludeSilent: false,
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

  it.each(["inSettings", "customizing", "savingLayout", "inAbout"] as const)("counts %s as a sheet up", (window) => {
    expect(aSheetIsUp(withUp(window))).toBe(true);
  });

  it.each(["creating", "askingToLeave", "askingToDiscard", "askingToSaveFirst", "askingToIncludeSilent"] as const)("counts %s as no sheet", (window) => {
    expect(aSheetIsUp(withUp(window))).toBe(false);
  });

  it.each(["creating", "inSettings", "customizing", "savingLayout", "inAbout", "askingToLeave", "askingToDiscard"] as const)("keeps the File menu quiet while %s", (window) => {
    expect(fileMenuAnswers(withUp(window))).toBe(false);
  });

  it.each(["askingToSaveFirst", "askingToIncludeSilent"] as const)("lets the File menu answer while %s", (window) => {
    expect(fileMenuAnswers(withUp(window))).toBe(true);
  });
});
