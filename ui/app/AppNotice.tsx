import type { PluginStopped } from "../bridge";
import { actionLabel, SHOW_IN_FINDER, type ListAction } from "../model/wordStress/listHealth";
import { OPENS_TEACH_YOUR_SOUNDS } from "../teachSounds/teachSoundsState";

export interface AppNoticeProps {
  readonly shownNotice: string | null;
  readonly notice: string | null;
  readonly teachingNudge: string | null;
  readonly exportInFinder: string | null;
  readonly pluginStopped: PluginStopped | null;
  readonly stressListAction: ListAction | null;
  readonly dialogIsUp: boolean;
  readonly onTeach: () => void;
  readonly onShowInFinder: (shown: string) => void;
  readonly onRestart: (stopped: PluginStopped) => void;
  readonly onStressListAction: (action: ListAction) => void;
  readonly onDismiss: () => void;
}

export function AppNotice({
  shownNotice,
  notice,
  teachingNudge,
  exportInFinder,
  pluginStopped,
  stressListAction,
  dialogIsUp,
  onTeach,
  onShowInFinder,
  onRestart,
  onStressListAction,
  onDismiss,
}: AppNoticeProps) {
  if (!shownNotice) return null;
  return (
    <div className="app-notice" inert={dialogIsUp}>
      <p role="alert">{shownNotice}</p>
      {teachingNudge !== null && teachingNudge === notice && (
        <button type="button" onClick={onTeach}>
          {OPENS_TEACH_YOUR_SOUNDS}
        </button>
      )}
      {exportInFinder !== null && (
        <button type="button" onClick={() => onShowInFinder(exportInFinder)}>
          {SHOW_IN_FINDER}
        </button>
      )}
      {pluginStopped?.notice === notice && (
        <button type="button" onClick={() => onRestart(pluginStopped)}>
          Restart
        </button>
      )}
      {stressListAction !== null && (
        <button type="button" onClick={() => onStressListAction(stressListAction)}>
          {actionLabel(stressListAction)}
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
