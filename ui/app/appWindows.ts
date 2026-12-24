export interface WindowsUp {
  readonly creating: boolean;
  readonly inSettings: boolean;
  readonly customizing: boolean;
  readonly customizingStrip: boolean;
  readonly savingLayout: boolean;
  readonly inAbout: boolean;
  readonly askingToLeave: boolean;
  readonly askingToDiscard: boolean;
  readonly askingToSaveFirst: boolean;
  readonly askingToIncludeSilent: boolean;
  readonly askingToApplyToTheTake: boolean;
  readonly enlargingAPicture: boolean;
  readonly settingFades: boolean;
}

export const aSheetIsUp = ({ inSettings, customizing, customizingStrip, savingLayout, inAbout, askingToApplyToTheTake }: WindowsUp) =>
  inSettings || customizing || customizingStrip || savingLayout || inAbout || askingToApplyToTheTake;

export const fileMenuAnswers = (up: WindowsUp) => !(up.askingToLeave || up.askingToDiscard || up.creating || up.enlargingAPicture || up.settingFades || aSheetIsUp(up));

export const aDialogIsUp = (up: WindowsUp) =>
  up.creating || aSheetIsUp(up) || up.askingToLeave || up.askingToDiscard || up.askingToSaveFirst || up.askingToIncludeSilent || up.enlargingAPicture || up.settingFades;

export const sheetOpensFromTheMenu = (up: WindowsUp, covered: boolean) => !covered && !aDialogIsUp(up);
