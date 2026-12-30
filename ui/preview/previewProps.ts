import type { AppProps } from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { createPreviewProvider } from "./previewProvider";
import type { SavedChatEntry } from "../bridge";
import type { Scene } from "./scenes";

export type PreviewBridge = ReturnType<typeof createFakeBridge>;

const PREVIEW_SONG = "Preview Song";

function withEarlierChat(bridge: PreviewBridge, entries: SavedChatEntry[]) {
  bridge.savedAs = PREVIEW_SONG;
  bridge.chats[PREVIEW_SONG] = entries;
}

export function previewProps(scene: Scene): AppProps & { bridge: PreviewBridge } {
  const bridge = createFakeBridge(scene.project);
  bridge.apiKey = scene.apiKey;
  bridge.appliesTheCycle = true;
  bridge.pluginsView = scene.plugins;
  bridge.aiAppsNow = scene.aiApps;
  bridge.taughtSoundsKept = scene.taughtSounds.map((sound) => ({ ...sound, hits: sound.hits.map((hit) => ({ ...hit })) }));
  bridge.nextTaughtId = Math.max(-1, ...scene.taughtSounds.map((sound) => sound.id)) + 1;
  bridge.phraseWillTeach = scene.phraseWillTeach;
  bridge.preferencesKept = [...scene.preferences];
  bridge.remembering = scene.preferences.length > 0;
  bridge.wordStresses = structuredClone(scene.wordStresses);
  bridge.keptColourTheme = scene.colourTheme;
  if (scene.opening.type === "takeNudge") bridge.takeKept = scene.opening.take;
  if (scene.opening.type === "keptVersions" && scene.opening.step !== "keepNeverSaved") bridge.savedAs = PREVIEW_SONG;
  if (scene.opening.type === "projectOpening") {
    bridge.pickedInOpenPanel = { name: scene.opening.opening.name, project: scene.project };
    bridge.holdOpen = true;
  }
  if (scene.opening.type === "tone") {
    const { picked, examples, reading } = scene.opening;
    bridge.pickedExamples = picked;
    bridge.measuredExamples = examples;
    bridge.readingOf = () => reading;
  }
  if (scene.opening.type === "bounce") bridge.savedAs = PREVIEW_SONG;
  if (scene.opening.type === "lensPanel") bridge.savedLensesKept = { lenses: structuredClone(scene.opening.saved), trouble: null };
  if (scene.proposal) bridge.nextProposal = scene.proposal;
  if (scene.earlier) withEarlierChat(bridge, scene.earlier);
  const provider = createPreviewProvider(scene.scripts);
  return { bridge, createProvider: () => provider };
}
