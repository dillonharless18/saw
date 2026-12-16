export interface WindowsUp {
  readonly creating: boolean;
  readonly inSettings: boolean;
  readonly customizing: boolean;
  readonly savingLayout: boolean;
  readonly askingToLeave: boolean;
  readonly askingToDiscard: boolean;
  readonly askingToSaveFirst: boolean;
  readonly askingToIncludeSilent: boolean;
}

export const aSheetIsUp = ({ inSettings, customizing, savingLayout }: WindowsUp) => inSettings || customizing || savingLayout;

export const fileMenuAnswers = (up: WindowsUp) => !(up.askingToLeave || up.creating || aSheetIsUp(up));

export const aDialogIsUp = (up: WindowsUp) =>
  up.creating || aSheetIsUp(up) || up.askingToLeave || up.askingToDiscard || up.askingToSaveFirst || up.askingToIncludeSilent;
