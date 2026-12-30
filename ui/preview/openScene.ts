import { fireEvent, getConfig, screen, waitFor, within } from "@testing-library/dom";

import type { BounceFinished, KeptVersion } from "../bridge";
import { SOUNDS_IN_USE_NAME } from "../pianoRoll/SoundsInUseSwitch";
import { BOUNCE_WORDS } from "../TrackMenu";
import { OPENS_TEACH_YOUR_SOUNDS, TEACH_YOUR_SOUNDS } from "../teachSounds/teachSoundsState";
import type { PreviewBridge } from "./previewProps";
import type { KeptVersionsStep, LensPanelStep, Scene } from "./scenes";

async function askClaude(question: string, shows: string) {
  const box = await screen.findByLabelText("Ask Claude");
  fireEvent.input(box, { target: { value: question } });
  fireEvent.keyDown(box, { key: "Enter" });
  await screen.findByText(shows);
}

async function openDrawnEffect(strip: string, effect: string) {
  fireEvent.click((await screen.findAllByRole("button", { name: new RegExp(`^${strip}: open effect \\d+, ${effect}`) }))[0]);
  await screen.findByRole("dialog", { name: `${strip}: ${effect}` });
}

const withinAct = (act: () => unknown): Promise<unknown> => getConfig().asyncWrapper(async () => act());

async function showLanes(lanes: readonly string[]) {
  for (const lane of lanes) fireEvent.click(await screen.findByRole("button", { name: lane }));
}

async function takeLensPanelStep(step: LensPanelStep) {
  const panel = await screen.findByRole("region", { name: "Lenses" });
  switch (step.type) {
    case "none":
      return;
    case "open":
      fireEvent.click(await within(panel).findByRole("button", { name: `More about ${step.lens}` }));
      return;
    case "find":
      fireEvent.input(await within(panel).findByRole("searchbox", { name: "Find a lens" }), { target: { value: step.words } });
      return;
    case "blend":
      fireEvent.click(await within(panel).findByRole("button", { name: "Blend…" }));
      await within(panel).findByRole("region", { name: "Blend" });
      return;
  }
}

async function openTrackMenu(track: string) {
  fireEvent.contextMenu(within(await screen.findByRole("navigation", { name: "Tracks" })).getByRole("button", { name: track }));
  return screen.findByRole("menu", { name: track });
}

async function keepAiOut(tracks: readonly string[]) {
  for (const track of tracks) {
    fireEvent.click(await screen.findByRole("button", { name: `${track}: keep AI out` }));
    await waitFor(() => {
      if (screen.getByRole("button", { name: `${track}: keep AI out` }).getAttribute("aria-pressed") !== "true") throw new Error(`${track} does not keep AI out yet`);
    });
  }
}

async function bounce(bridge: PreviewBridge, track: string, finished: BounceFinished | null) {
  fireEvent.click(within(await openTrackMenu(track)).getByRole("menuitem", { name: BOUNCE_WORDS }));
  await screen.findByText(`Bouncing “${track}”…`);
  if (finished === null) return;
  await withinAct(() => bridge.finishBounce(finished));
  await screen.findByText(finished.words);
}

async function showKeptVersions(bridge: PreviewBridge, kept: KeptVersion[], step: KeptVersionsStep) {
  bridge.keptVersions = async () => kept;
  if (step === "keepNeverSaved") {
    await withinAct(() => bridge.chooseFromFileMenu("keepVersion"));
    await screen.findByRole("alertdialog", { name: "Save the project first?" });
    return;
  }
  if (step === "keep") {
    await withinAct(() => bridge.chooseFromFileMenu("keepVersion"));
    fireEvent.input(await screen.findByRole("textbox", { name: "Name" }), { target: { value: "before the new chorus" } });
    return;
  }
  await withinAct(() => bridge.chooseFromFileMenu("keptVersions"));
  const first = kept[0]?.name ?? "";
  const panel = await screen.findByRole("dialog", { name: "Kept Versions" });
  if (step === "rename") fireEvent.click(await within(panel).findByRole("button", { name: `Rename “${first}”` }));
  if (step === "delete") fireEvent.click(await within(panel).findByRole("button", { name: `Delete “${first}”…` }));
}

export async function openScene(scene: Scene, bridge: PreviewBridge): Promise<void> {
  await (scene.project.arrangement === "mix" ? screen.findByRole("region", { name: "Mixer" }) : screen.findByLabelText(/^(Piano roll|Step grid)$/));
  const { opening } = scene;
  switch (opening.type) {
    case "none":
      return;
    case "ask":
      await askClaude(opening.question, opening.shows);
      return;
    case "fileMenu":
      await withinAct(() => bridge.chooseFromFileMenu(opening.item));
      return;
    case "exportFinished":
      await withinAct(() => bridge.chooseFromFileMenu(opening.item));
      await withinAct(() => bridge.finishExport(opening.finished));
      await screen.findByRole("button", { name: "Show in Finder" });
      return;
    case "settings":
      await withinAct(() => bridge.chooseSettingsFromMenu());
      fireEvent.click(await screen.findByRole("tab", { name: opening.pane }));
      await screen.findByRole("tabpanel", { name: opening.pane });
      return;
    case "about":
      await withinAct(() => bridge.chooseAboutFromMenu());
      await screen.findByRole("dialog", { name: "About SAW" });
      return;
    case "teachSounds":
      await withinAct(() => bridge.chooseTeachSoundsFromMenu());
      await screen.findByRole("dialog", { name: TEACH_YOUR_SOUNDS });
      return;
    case "takeNudge": {
      const unclear = opening.take.hits.filter((hit) => hit.unclear).length;
      await withinAct(() => bridge.emitRecorded({ project: scene.project, leftOut: "", beatbox: { hits: opening.take.hits.length, unclear } }));
      fireEvent.click(await screen.findByRole("button", { name: OPENS_TEACH_YOUR_SOUNDS }));
      await screen.findByRole("region", { name: `Your take on ${opening.take.track}` });
      return;
    }
    case "soundSettings":
      fireEvent.click(await screen.findByRole("button", { name: new RegExp(`^${opening.track}: edit sound`) }));
      await screen.findByRole("dialog", { name: `${opening.track}: sound settings` });
      return;
    case "drawnEffect":
      await openDrawnEffect(opening.strip, opening.effect);
      return;
    case "lanes":
      await showLanes(opening.lanes);
      return;
    case "knobLanes":
      await showLanes(opening.lanes);
      await openDrawnEffect(opening.strip, opening.effect);
      return;
    case "soundsInUse":
      fireEvent.click(await screen.findByRole("button", { name: SOUNDS_IN_USE_NAME }));
      return;
    case "lyricsList":
      if (opening.asked) await askClaude(opening.asked.question, opening.asked.shows);
      fireEvent.click(await screen.findByRole("button", { name: "Lyrics" }));
      await screen.findByRole("region", { name: "Your stress marks" });
      return;
    case "levels":
      await withinAct(() => {
        bridge.emitLevels(opening.levels);
        bridge.emitMasterLevel(opening.master);
        bridge.emitBusLevels(opening.buses ?? []);
      });
      return;
    case "liveNotes":
      await withinAct(() => bridge.emitLiveNotes(opening.live));
      return;
    case "projectOpening":
      await withinAct(() => bridge.chooseFromFileMenu("open"));
      await waitFor(() => {
        if (bridge.openCalls === 0) throw new Error("Open has not asked for a folder yet");
      });
      await withinAct(() => bridge.tellOpening(opening.opening));
      await screen.findByRole("progressbar", { name: "Plugins started" });
      return;
    case "tone":
      await withinAct(() => bridge.chooseFromFileMenu("setTheTone"));
      await screen.findByRole("region", { name: "The tone" });
      return;
    case "strip":
      await withinAct(() => bridge.setStrip(opening.kept));
      if (!opening.customizing) return;
      await withinAct(() => bridge.chooseCustomizeStripFromMenu());
      await screen.findByRole("dialog", { name: "Customize Strip" });
      return;
    case "lensPanel":
      fireEvent.click(await screen.findByRole("button", { name: /^Lens/ }));
      await takeLensPanelStep(opening.step);
      return;
    case "trackHeads":
      await withinAct(() => opening.hidden.forEach((part) => bridge.chooseTrackHeadFromMenu(part)));
      return;
    case "trackMenu":
      await openTrackMenu(opening.track);
      return;
    case "bounce":
      await bounce(bridge, opening.track, opening.finished);
      return;
    case "keptVersions":
      await showKeptVersions(bridge, opening.kept, opening.step);
      return;
    case "keepAiOut":
      await askClaude(opening.asked.question, opening.asked.shows);
      await keepAiOut(opening.tracks);
      fireEvent.click(await screen.findByRole("button", { name: /Proposal open in the piano roll/ }));
      return;
  }
}
