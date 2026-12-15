import { fireEvent, getConfig, screen } from "@testing-library/dom";

import type { PreviewBridge } from "./previewProps";
import type { Scene } from "./scenes";

async function askClaude(question: string, shows: string) {
  const box = await screen.findByLabelText("Ask Claude");
  fireEvent.input(box, { target: { value: question } });
  fireEvent.keyDown(box, { key: "Enter" });
  await screen.findByText(shows);
}

export async function openScene(scene: Scene, bridge: PreviewBridge): Promise<void> {
  await (scene.project.arrangement === "mix" ? screen.findByRole("region", { name: "Mixer" }) : screen.findByLabelText("Piano roll"));
  const { opening } = scene;
  if (opening.type === "ask") await askClaude(opening.question, opening.shows);
  if (opening.type === "fileMenu") await getConfig().asyncWrapper(async () => bridge.chooseFromFileMenu(opening.item));
  if (opening.type === "settings") {
    await getConfig().asyncWrapper(async () => bridge.chooseSettingsFromMenu());
    fireEvent.click(await screen.findByRole("tab", { name: opening.pane }));
    await screen.findByRole("tabpanel", { name: opening.pane });
  }
  if (opening.type === "takeNudge") {
    const unclear = opening.take.hits.filter((hit) => hit.unclear).length;
    await getConfig().asyncWrapper(async () => bridge.emitRecorded({ project: scene.project, leftOut: "", beatbox: { hits: opening.take.hits.length, unclear } }));
    fireEvent.click(await screen.findByRole("button", { name: "Teach Your Sounds…" }));
    await screen.findByRole("region", { name: `Your take on ${opening.take.track}` });
  }
  if (opening.type === "soundSettings") {
    fireEvent.click(await screen.findByRole("button", { name: new RegExp(`^${opening.track}: edit sound`) }));
    await screen.findByRole("dialog", { name: `${opening.track}: sound settings` });
  }
  if (opening.type === "levels")
    await getConfig().asyncWrapper(async () => {
      bridge.emitLevels(opening.levels);
      bridge.emitMasterLevel(opening.master);
    });
  if (opening.type === "trackHeads") await getConfig().asyncWrapper(async () => opening.hidden.forEach((part) => bridge.chooseTrackHeadFromMenu(part)));
}
