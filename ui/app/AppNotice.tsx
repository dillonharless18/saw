import type { PluginStopped } from "../bridge";

export interface AppNoticeProps {
  readonly shownNotice: string | null;
  readonly notice: string | null;
  readonly teachingNudge: string | null;
  readonly exportInFinder: string | null;
  readonly pluginStopped: PluginStopped | null;
  readonly dialogIsUp: boolean;
  readonly onTeach: () => void;
  readonly onShowInFinder: (shown: string) => void;
  readonly onRestart: (stopped: PluginStopped) => void;
  readonly onDismiss: () => void;
}

export function AppNotice({ shownNotice, notice, teachingNudge, exportInFinder, pluginStopped, dialogIsUp, onTeach, onShowInFinder, onRestart, onDismiss }: AppNoticeProps) {
  if (!shownNotice) return null;
  return (
    <div className="app-notice" inert={dialogIsUp}>
      <p role="alert">{shownNotice}</p>
      {teachingNudge !== null && teachingNudge === notice && (
        <button type="button" onClick={onTeach}>
          Teach Your Sounds…
        </button>
      )}
      {exportInFinder !== null && (
        <button type="button" onClick={() => onShowInFinder(exportInFinder)}>
          Show in Finder
        </button>
      )}
      {pluginStopped?.notice === notice && (
        <button type="button" onClick={() => onRestart(pluginStopped)}>
          Restart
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
