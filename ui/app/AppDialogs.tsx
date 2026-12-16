import type { Bridge } from "../bridge";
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
import type { EditResults } from "./appShell";
import type { useAppWindows } from "./useAppWindows";
import type { useExports } from "./useExports";
import type { useProjectFiles } from "./useProjectFiles";

export interface AppDialogsProps {
  readonly bridge: Bridge;
  readonly files: ReturnType<typeof useProjectFiles>;
  readonly exports: ReturnType<typeof useExports>;
  readonly windows: ReturnType<typeof useAppWindows>;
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
  const { settingsRaised, settingsStartOn, settingsOnTake, settingsClosed, customizing, setCustomizing, savingLayout, setSavingLayout, toolbarMenuAt, setToolbarMenuAt, dialogIsUp, openCustomizeToolbar } = windows;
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
