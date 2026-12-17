import { AboutWindow } from "../about/AboutWindow";
import { noticesShown, SHIPPED_NOTICES } from "../about/notices";
import type { Bridge, ProjectView } from "../bridge";
import { DiscardProposalDialog } from "../DiscardProposalDialog";
import { ExportSilentDialog } from "../ExportSilentDialog";
import { SaveLayoutSheet } from "../layouts/SaveLayoutSheet";
import type { Spent } from "../model/usage";
import { NewProjectDialog } from "../NewProjectDialog";
import { SaveFirstDialog } from "../SaveFirstDialog";
import { SettingsWindow } from "../settings/SettingsWindow";
import { CustomizeToolbar } from "../toolbar/CustomizeToolbar";
import { ToolbarMenu } from "../toolbar/ToolbarMenu";
import type { ToolbarHidden } from "../toolbar/toolbarItems";
import { UnsavedChangesDialog } from "../UnsavedChangesDialog";
import type { Leaving } from "../leaving";
import type { SettingsPane } from "../settings/settingsPanes";
import type { MenuAt } from "../useKeptOnScreen";
import type { EditResults } from "./useEditResults";

type Answer = ((yes: boolean) => void) | null;

export interface FileDialogs {
  readonly creating: boolean;
  readonly setCreating: (creating: boolean) => void;
  readonly createError: string | null;
  readonly opening: boolean;
  readonly blocked: string | null;
  readonly replaceProject: (open: () => Promise<ProjectView>) => void;
  readonly projectName: string;
  readonly saveFirstAnswer: Answer;
  readonly leaving: {
    readonly leaving: Leaving;
    readonly cancelLeaving: () => void;
    readonly saveThenLeave: () => void;
    readonly leaveWithoutSaving: () => void;
  };
}

export interface ExportDialogs {
  readonly includeSilentAnswer: Answer;
  readonly silentCount: number;
}

export interface WindowDialogs {
  readonly settingsRaised: number | null;
  readonly settingsStartOn: SettingsPane;
  readonly settingsOnTake: boolean;
  readonly settingsClosed: () => void;
  readonly customizing: boolean;
  readonly setCustomizing: (customizing: boolean) => void;
  readonly savingLayout: boolean;
  readonly setSavingLayout: (saving: boolean) => void;
  readonly inAbout: boolean;
  readonly setInAbout: (inAbout: boolean) => void;
  readonly toolbarMenuAt: MenuAt | null;
  readonly setToolbarMenuAt: (at: MenuAt | null) => void;
  readonly dialogIsUp: boolean;
  readonly openCustomizeToolbar: () => void;
}

export interface AppDialogsProps {
  readonly bridge: Bridge;
  readonly files: FileDialogs;
  readonly exports: ExportDialogs;
  readonly windows: WindowDialogs;
  readonly edits: Pick<EditResults, "discardAnswer" | "stopAsking">;
  readonly sessionSpent: Spent;
  readonly toolbarHidden: ToolbarHidden;
  readonly setToolbarHidden: (hidden: ToolbarHidden) => Promise<void>;
}

export function AppDialogs({ bridge, files, exports, windows, edits, sessionSpent, toolbarHidden, setToolbarHidden }: AppDialogsProps) {
  const { creating, setCreating, createError, opening, blocked, replaceProject, projectName, saveFirstAnswer } = files;
  const { leaving, cancelLeaving, saveThenLeave, leaveWithoutSaving } = files.leaving;
  const askingToLeave = leaving.asking;
  const { includeSilentAnswer, silentCount } = exports;
  const { settingsRaised, settingsStartOn, settingsOnTake, settingsClosed, customizing, setCustomizing, savingLayout, setSavingLayout, inAbout, setInAbout, toolbarMenuAt, setToolbarMenuAt, dialogIsUp, openCustomizeToolbar } = windows;
  const { discardAnswer, stopAsking } = edits;
  return (
    <>
      {creating && !askingToLeave && (
        <NewProjectDialog
          error={createError}
          blocked={blocked}
          onCreate={(meter) => blocked || replaceProject(() => bridge.newProject(meter))}
          onDemo={() => blocked || replaceProject(() => bridge.newFromDemo())}
          onCancel={() => opening || setCreating(false)}
        />
      )}
      {settingsRaised !== null && !askingToLeave && <SettingsWindow bridge={bridge} spent={sessionSpent} raised={settingsRaised} startOn={settingsStartOn} onTake={settingsOnTake} onClose={settingsClosed} />}
      {customizing && !askingToLeave && <CustomizeToolbar hidden={toolbarHidden} onChange={setToolbarHidden} onClose={() => setCustomizing(false)} />}
      {savingLayout && !askingToLeave && <SaveLayoutSheet onSave={(name) => bridge.saveLayoutAs(name)} onClose={() => setSavingLayout(false)} />}
      {inAbout && !askingToLeave && <AboutWindow notices={noticesShown(SHIPPED_NOTICES)} onClose={() => setInAbout(false)} />}
      {toolbarMenuAt && !dialogIsUp && <ToolbarMenu at={toolbarMenuAt} onCustomize={openCustomizeToolbar} onClose={() => setToolbarMenuAt(null)} />}
      {saveFirstAnswer && <SaveFirstDialog onSave={() => saveFirstAnswer(true)} onCancel={() => saveFirstAnswer(false)} />}
      {includeSilentAnswer && (
        <ExportSilentDialog count={silentCount} onLeaveOut={() => includeSilentAnswer(false)} onInclude={() => includeSilentAnswer(true)} />
      )}
      {discardAnswer && (
        <DiscardProposalDialog
          onDiscard={(dontAskAgain) => {
            if (dontAskAgain) stopAsking();
            discardAnswer(true);
          }}
          onCancel={() => discardAnswer(false)}
        />
      )}
      {askingToLeave && (
        <UnsavedChangesDialog
          name={projectName}
          error={leaving.error}
          saving={leaving.saving}
          onSave={saveThenLeave}
          onDiscard={leaveWithoutSaving}
          onCancel={cancelLeaving}
        />
      )}
    </>
  );
}
