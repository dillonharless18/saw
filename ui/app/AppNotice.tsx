import type { PluginStopped } from "../bridge";
import { actionLabel, SHOW_IN_FINDER, type ListAction } from "../model/wordStress/listHealth";
import type { Notice, NoticeAction } from "../notice";
import { OPENS_TEACH_YOUR_SOUNDS } from "../teachSounds/teachSoundsState";

export interface AppNoticeProps {
  readonly shownNotice: string | null;
  readonly notice: Notice | null;
  readonly pluginStopped: PluginStopped | null;
  readonly dialogIsUp: boolean;
  readonly onTeach: () => void;
  readonly onShowInFinder: (shown: string) => void;
  readonly onRestart: (stopped: PluginStopped) => void;
  readonly onStressListAction: (action: ListAction) => void;
  readonly onDismiss: () => void;
}

interface Button {
  readonly label: string;
  readonly press: () => void;
}

type ButtonProps = Omit<AppNoticeProps, "shownNotice" | "notice" | "dialogIsUp" | "onDismiss">;

function buttonFor(action: NoticeAction, { pluginStopped, onTeach, onShowInFinder, onRestart, onStressListAction }: ButtonProps): Button | null {
  switch (action.type) {
    case "teach":
      return { label: OPENS_TEACH_YOUR_SOUNDS, press: onTeach };
    case "showInFinder":
      return { label: SHOW_IN_FINDER, press: () => onShowInFinder(action.path) };
    case "restart":
      return pluginStopped === action.stopped ? { label: "Restart", press: () => onRestart(action.stopped) } : null;
    case "wordStressList":
      return { label: actionLabel(action.action), press: () => onStressListAction(action.action) };
  }
}

export function AppNotice({ shownNotice, notice, dialogIsUp, onDismiss, ...buttons }: AppNoticeProps) {
  if (!shownNotice) return null;
  const button = notice?.action ? buttonFor(notice.action, buttons) : null;
  return (
    <div className="app-notice" inert={dialogIsUp}>
      <p role="alert">{shownNotice}</p>
      {button && (
        <button type="button" onClick={button.press}>
          {button.label}
        </button>
      )}
      {notice && (
        <button type="button" className="quiet" onClick={onDismiss}>
          Dismiss
        </button>
      )}
    </div>
  );
}
