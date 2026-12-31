import { AboutWindow } from "../about/AboutWindow";
import { loadThirdPartyNotices, NOTICES_SHIPPED } from "../about/notices";
import type { AskFirst, Bridge, OpenedProject } from "../bridge";
import { DiscardProposalDialog } from "../DiscardProposalDialog";
import { ExportSilentDialog } from "../ExportSilentDialog";
import { SaveLayoutSheet } from "../layouts/SaveLayoutSheet";
import type { Spent } from "../model/usage";
import { NewProjectDialog } from "../NewProjectDialog";
import { SaveFirstDialog, type SaveFirstWhy } from "../SaveFirstDialog";
import { SettingsWindow } from "../settings/SettingsWindow";
import { ApplyToTakeDialog } from "../teachSounds/ApplyToTakeDialog";
import type { TeachSounds } from "../teachSounds/useTeachSoundsWindow";
import { CustomizeToolbar } from "../toolbar/CustomizeToolbar";
import { CustomizeMenu } from "../CustomizeMenu";
import { CustomizeStrip } from "../strip/CustomizeStrip";
import type { Strip } from "../strip/useStrip";
import type { ToolbarHidden } from "../toolbar/toolbarItems";
import type { Leaving } from "../leaving";
import type { TryColoursOn } from "../useColourTheme";
import type { MenuAt } from "../useKeptOnScreen";
import type { WindowsUp } from "./appWindows";
import type { EditResults } from "./useEditResults";

type Answer = ((yes: boolean) => void) | null;

export interface FileDialogs {
  readonly creating: boolean;
  readonly setCreating: (creating: boolean) => void;
  readonly createError: string | null;
  readonly opening: boolean;
  readonly blocked: string | null;
  readonly makeNew: (make: () => Promise<OpenedProject | AskFirst>) => void;
  readonly saveFirstAnswer: Answer;
  readonly saveFirstWhy: SaveFirstWhy;
  readonly leaving: { readonly leaving: Leaving };
}

export interface ExportDialogs {
  readonly includeSilentAnswer: Answer;
  readonly silentCount: number;
}

export interface WindowDialogs {
  readonly up: Pick<WindowsUp, "askingToApplyToTheTake">;
  readonly settingsRaised: number | null;
  readonly settingsClosed: () => void;
  readonly teachFromSettings: () => void;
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
  readonly customizingStrip: boolean;
  readonly setCustomizingStrip: (customizing: boolean) => void;
  readonly stripMenuAt: MenuAt | null;
  readonly setStripMenuAt: (at: MenuAt | null) => void;
  readonly openCustomizeStrip: () => void;
}

export interface AppDialogsProps {
  readonly bridge: Bridge;
  readonly files: FileDialogs;
  readonly exports: ExportDialogs;
  readonly windows: WindowDialogs;
  readonly teachSounds: Pick<TeachSounds, "asking" | "apply" | "dontApply">;
  readonly edits: Pick<EditResults, "discardAnswer" | "stopAsking">;
  readonly sessionSpent: Spent;
  readonly toolbarHidden: ToolbarHidden;
  readonly setToolbarHidden: (hidden: ToolbarHidden) => Promise<void>;
  readonly onTryColoursOn: TryColoursOn;
  readonly strip: Strip;
}

export function AppDialogs({ bridge, files, exports, windows, teachSounds, edits, sessionSpent, toolbarHidden, setToolbarHidden, onTryColoursOn, strip }: AppDialogsProps) {
  const { creating, setCreating, createError, opening, blocked, makeNew, saveFirstAnswer } = files;
  const askingToLeave = files.leaving.leaving.asking;
  const { includeSilentAnswer, silentCount } = exports;
  const { settingsRaised, settingsClosed, teachFromSettings, customizing, setCustomizing, savingLayout, setSavingLayout, inAbout, setInAbout, toolbarMenuAt, setToolbarMenuAt, dialogIsUp, openCustomizeToolbar } = windows;
  const { customizingStrip, setCustomizingStrip, stripMenuAt, setStripMenuAt, openCustomizeStrip } = windows;
  const { discardAnswer, stopAsking } = edits;
  return (
    <>
      {creating && !askingToLeave && (
        <NewProjectDialog
          error={createError}
          blocked={blocked}
          onCreate={(meter) => blocked || makeNew(() => bridge.newProject(meter))}
          onDemo={() => blocked || makeNew(() => bridge.newFromDemo())}
          onCancel={() => opening || setCreating(false)}
        />
      )}
      {settingsRaised !== null && !askingToLeave && <SettingsWindow bridge={bridge} spent={sessionSpent} raised={settingsRaised} onTryColoursOn={onTryColoursOn} onTeachSounds={teachFromSettings} onClose={settingsClosed} />}
      {customizing && !askingToLeave && <CustomizeToolbar hidden={toolbarHidden} onChange={setToolbarHidden} onClose={() => setCustomizing(false)} />}
      {customizingStrip && !askingToLeave && <CustomizeStrip arranged={strip.arranged} onChange={strip.arrange} onClose={() => setCustomizingStrip(false)} />}
      {savingLayout && !askingToLeave && <SaveLayoutSheet onSave={(name) => bridge.saveLayoutAs(name)} onClose={() => setSavingLayout(false)} />}
      {inAbout && !askingToLeave && <AboutWindow notices={NOTICES_SHIPPED} thirdPartyNotices={loadThirdPartyNotices} onClose={() => setInAbout(false)} />}
      {toolbarMenuAt && !dialogIsUp && <CustomizeMenu at={toolbarMenuAt} label="Toolbar" item="Customize Toolbar…" onCustomize={openCustomizeToolbar} onClose={() => setToolbarMenuAt(null)} />}
      {stripMenuAt && !dialogIsUp && <CustomizeMenu at={stripMenuAt} label="Strip" item="Customize Strip…" onCustomize={openCustomizeStrip} onClose={() => setStripMenuAt(null)} />}
      {windows.up.askingToApplyToTheTake && <ApplyToTakeDialog onApply={teachSounds.apply} onDontApply={teachSounds.dontApply} />}
      {saveFirstAnswer && <SaveFirstDialog why={files.saveFirstWhy} onSave={() => saveFirstAnswer(true)} onCancel={() => saveFirstAnswer(false)} />}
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
    </>
  );
}
