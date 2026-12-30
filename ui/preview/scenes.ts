import type { AiAppsView, BounceFinished, BusLevelView, ExamplesPicked, ExportFinished, FileMenuItem, KeptVersion, LensBlend, LevelView, LiveNotesView, MasterSideView, PluginsView, Preference, ProjectOpening, ProjectView, SavedChatEntry, TakeView, TaughtSoundView, ToneExample, ToneReading } from "../bridge";
import type { SettingsPane } from "../settings/settingsPanes";
import type { TrackHeadPart } from "../trackHeads";
import type { FakeHit, NextProposal } from "../testing/fakeBridge";
import type { Script } from "../testing/scriptedProvider";
import type { StripKept } from "../strip/stripChoice";

export type Opening =
  | { type: "none" }
  | { type: "ask"; question: string; shows: string }
  | { type: "fileMenu"; item: FileMenuItem }
  | { type: "exportFinished"; item: FileMenuItem; finished: ExportFinished }
  | { type: "settings"; pane: SettingsPane }
  | { type: "about" }
  | { type: "teachSounds" }
  | { type: "soundSettings"; track: string }
  | { type: "levels"; levels: LevelView[]; master: MasterSideView[]; buses?: BusLevelView[] }
  | { type: "trackHeads"; hidden: TrackHeadPart[] }
  | { type: "takeNudge"; take: Omit<TakeView, "taught"> }
  | { type: "projectOpening"; opening: ProjectOpening }
  | { type: "drawnEffect"; strip: string; effect: string }
  | { type: "knobLanes"; lanes: string[]; strip: string; effect: string }
  | { type: "lanes"; lanes: string[] }
  | { type: "soundsInUse" }
  | { type: "lyricsList"; asked: Asked | null }
  | { type: "liveNotes"; live: LiveNotesView }
  | { type: "strip"; kept: StripKept; customizing: boolean }
  | { type: "tone"; picked: ExamplesPicked; examples: ToneExample[]; reading: ToneReading }
  | { type: "lensPanel"; saved: LensBlend[]; step: LensPanelStep }
  | { type: "trackMenu"; track: string }
  | { type: "bounce"; track: string; finished: BounceFinished | null }
  | { type: "keptVersions"; kept: KeptVersion[]; step: KeptVersionsStep }
  | { type: "keepAiOut"; asked: Asked; tracks: string[] };

export type KeptVersionsStep = "keepNeverSaved" | "keep" | "list" | "rename" | "delete";

export type LensPanelStep = { type: "none" } | { type: "open"; lens: string } | { type: "find"; words: string } | { type: "blend" };

export interface Asked {
  question: string;
  shows: string;
}

export interface Scene {
  name: string;
  project: ProjectView;
  apiKey: string | null;
  scripts: Script[];
  proposal: NextProposal | null;
  opening: Opening;
  plugins: PluginsView;
  aiApps: AiAppsView;
  taughtSounds: TaughtSoundView[];
  phraseWillTeach: FakeHit[];
  earlier: SavedChatEntry[] | null;
  colourTheme: string;
  preferences: Preference[];
  wordStresses: Record<string, Record<string, string>>;
}

export interface SceneFile {
  shows: string;
  scene: (name: string) => Scene;
}

const SCENES_FOLDER = "./scenes/";

const nameOfFile = (path: string) => path.slice(SCENES_FOLDER.length, -".ts".length);

const SCENE_FILES: Record<string, SceneFile> = Object.fromEntries(
  Object.entries(import.meta.glob<SceneFile>("./scenes/*.ts", { eager: true })).map(([path, file]) => [nameOfFile(path), file]),
);

export const SCENE_NAMES: readonly string[] = Object.keys(SCENE_FILES).sort();

export const sceneNamed = (name: string | null): Scene | null => {
  if (name === null) return null;
  return Object.hasOwn(SCENE_FILES, name) ? SCENE_FILES[name].scene(name) : null;
};

export const sceneShows = (name: string): string => (Object.hasOwn(SCENE_FILES, name) ? SCENE_FILES[name].shows : "");
