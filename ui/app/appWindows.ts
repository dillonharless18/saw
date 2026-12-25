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
  readonly deepDialogUp: boolean;
}

export const aSheetIsUp = ({ inSettings, customizing, customizingStrip, savingLayout, inAbout, askingToApplyToTheTake }: WindowsUp) =>
  inSettings || customizing || customizingStrip || savingLayout || inAbout || askingToApplyToTheTake;

export const fileMenuAnswers = (up: WindowsUp) => !(up.askingToLeave || up.askingToDiscard || up.creating || up.deepDialogUp || aSheetIsUp(up));

type QuestionsBeforeTheTake = Pick<WindowsUp, "askingToLeave" | "askingToDiscard" | "askingToSaveFirst" | "askingToIncludeSilent">;

export const theTakeQuestionWaits = (up: QuestionsBeforeTheTake) => up.askingToLeave || up.askingToDiscard || up.askingToSaveFirst || up.askingToIncludeSilent;

export const aQuestionIsAsked = (up: WindowsUp) => theTakeQuestionWaits(up) || up.askingToApplyToTheTake;

export const aDialogIsUp = (up: WindowsUp) =>
  up.creating || aSheetIsUp(up) || aQuestionIsAsked(up) || up.deepDialogUp;

export const sheetOpensFromTheMenu = (up: WindowsUp, covered: boolean) => !covered && !aDialogIsUp(up);
