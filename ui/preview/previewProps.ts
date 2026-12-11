import type { AppProps } from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { createPreviewProvider } from "./previewProvider";
import type { Scene } from "./scenes";

export type PreviewBridge = ReturnType<typeof createFakeBridge>;

export function previewProps(scene: Scene): AppProps & { bridge: PreviewBridge } {
  const bridge = createFakeBridge(scene.project);
  bridge.apiKey = scene.apiKey;
  bridge.pluginsView = scene.plugins;
  bridge.aiAppsNow = scene.aiApps;
  if (scene.proposal) bridge.nextProposal = scene.proposal;
  const provider = createPreviewProvider(scene.scripts);
  return { bridge, createProvider: () => provider };
}
