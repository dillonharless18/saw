import { asksFirst, type EditCommand, type EffectControl, type EffectStrip, type ProjectView, type TrackId, type TrackView } from "../bridge";
import { commandStep, sendHandStep } from "../handStep";
import { type CheckRun, type CheckStep, type Measured, pictureMatchesPage, type Scripts } from "./checkRun";

export const APPLES_LOWPASS = "au:aufx:lpas:appl";
export const SAWS_FILTER = "saw:filter";
export const TABLE_ASKED = "Show the check's table.";
const FOUR_FOUR = { numerator: 4, denominator: 4 };
const SYNTH = "synth";
const MIDDLE_C = 60;
const LOUD = 100;
const TRACKS_PAST_THE_OLD_LIMIT = 70;
const HARD_LEFT = -100;
const DARKER_BY = 0.8;
const HEARD = 0.001;
const ONE_SIDE_BY = 100;
const TURNED_DOWN_TO = 1 / 20;
const TURNED_TO = 1 / 8;
const KEPT_WITHIN = 0.01;
const THEME_DRAWN_WITHIN_MS = 500;

export function isDarker(filtered: Measured, open: Measured): boolean {
  return filtered.left > HEARD && open.left > HEARD && filtered.brightness < open.brightness * DARKER_BY;
}

export function soundsTheSame(after: Measured, before: Measured): boolean {
  const near = (a: number, b: number) => Math.abs(a - b) <= Math.max(Math.abs(b) * KEPT_WITHIN, HEARD);
  return before.left > HEARD && near(after.left, before.left) && near(after.right, before.right) && near(after.brightness, before.brightness);
}

export function isOnTheLeftAlone(measured: Measured): boolean {
  return measured.left > HEARD && measured.right < measured.left / ONE_SIDE_BY;
}

function sure(holds: boolean, otherwise: string): asserts holds {
  if (!holds) throw new Error(otherwise);
}

function trackAt(project: ProjectView, place: number): TrackView {
  const track = project.tracks.at(place);
  sure(track !== undefined, `the project has no track at ${place}`);
  return track;
}

function lastTrack(project: ProjectView): TrackView {
  return trackAt(project, project.tracks.length - 1);
}

async function edited(run: CheckRun, command: EditCommand): Promise<ProjectView> {
  const { project } = await sendHandStep(run.bridge, commandStep(command));
  run.show(project);
  return project;
}

async function freshProject(run: CheckRun): Promise<ProjectView> {
  await run.bridge.leavingForNew(true);
  const made = await run.bridge.newProject(FOUR_FOUR);
  sure(!asksFirst(made), "a new project asked first");
  run.show(made.project);
  return made.project;
}

async function synthWithANote(run: CheckRun, project: ProjectView): Promise<TrackView> {
  const { project: added } = await sendHandStep(run.bridge, { type: "addTrack", sound: SYNTH });
  const track = lastTrack(added);
  const filled = await edited(run, { type: "addNote", trackId: track.id, pitch: MIDDLE_C, startTick: 0, durationTicks: project.ticksPerBar * 2, velocity: LOUD });
  return lastTrack(filled);
}

function cutoffOf(controls: readonly EffectControl[]): EffectControl {
  const cutoff = controls.find((control) => /cutoff/i.test(control.name)) ?? controls.at(0);
  sure(cutoff !== undefined, "the plugin has no controls");
  return cutoff;
}

async function turnedDown(run: CheckRun, of: EffectStrip): Promise<void> {
  const cutoff = cutoffOf(await run.bridge.effectControls(of, 0));
  await run.bridge.dragEffectControl(of, 0, cutoff.id, cutoff.least + (cutoff.most - cutoff.least) * TURNED_DOWN_TO);
  run.show(await run.bridge.endDrag());
}

function stemOf(measured: readonly Measured[], trackName: string): Measured {
  const stem = measured.find((file) => file.file.endsWith(` ${trackName}.wav`));
  sure(stem !== undefined, `no stem for "${trackName}" among ${measured.map((file) => file.file).join(", ")}`);
  return stem;
}

const pageDraws: CheckStep = {
  name: "the page draws",
  run: async (run) => {
    await run.waitFor("the chat box", run.page.isDrawn);
    const sizes = run.page.sizes();
    run.note(`sizes ${JSON.stringify(sizes)}`);
    sure(sizes.innerWidth > 0 && sizes.innerHeight > 0 && sizes.drawnHeight > 0, `the page is drawn at no size: ${JSON.stringify(sizes)}`);
    const picture = await run.picture("launch");
    run.note(`picture ${picture.width}x${picture.height} pixels`);
    sure(pictureMatchesPage(picture, sizes), `the picture is ${picture.width}x${picture.height} pixels, not the page's ${sizes.innerWidth}x${sizes.innerHeight} points at ${sizes.pixelRatio}x`);
  },
};

const FIRST_EFFECT = 1;
const PLUGIN_STARTS_WITHIN_MS = 20_000;
const ASK_AGAIN_MS = 250;

export interface ControlRead {
  name: string;
  least: number;
  most: number;
  now: number;
}

export function controlRead(words: string, wanted: RegExp): ControlRead | null {
  for (const line of words.split("\n")) {
    const read = /^(.+?): (-?[\d.]+) to (-?[\d.]+)[^,]*, now (-?[\d.]+)/.exec(line.trim());
    if (read !== null && wanted.test(read[1]!)) return { name: read[1]!, least: Number(read[2]), most: Number(read[3]), now: Number(read[4]) };
  }
  return null;
}

async function wordsOnceRead(run: CheckRun, track: string): Promise<string> {
  let lastly: unknown = null;
  for (let waited = 0; waited < PLUGIN_STARTS_WITHIN_MS; waited += ASK_AGAIN_MS) {
    try {
      return await run.bridge.pluginControls(track, FIRST_EFFECT, "");
    } catch (refused) {
      lastly = refused;
      await run.wait(ASK_AGAIN_MS);
    }
  }
  throw lastly;
}

async function lowpassCutoff(run: CheckRun, track: string): Promise<ControlRead> {
  const words = await wordsOnceRead(run, track);
  const cutoff = controlRead(words, /cutoff/i);
  sure(cutoff !== null, `AULowpass on "${track}" gave no cutoff among: ${words}`);
  return cutoff;
}

const lowpassLoads: CheckStep = {
  name: "Apple's AULowpass loads on a track",
  run: async (run) => {
    const project = await freshProject(run);
    const track = trackAt(project, 0);
    await edited(run, { type: "addEffect", of: { strip: "track", track: track.id }, pluginId: APPLES_LOWPASS });
    const cutoff = await lowpassCutoff(run, track.name);
    run.note(`${cutoff.name}: ${cutoff.least} to ${cutoff.most}, now ${cutoff.now}`);
  },
};

const duplicateKeepsTheSetting: CheckStep = {
  name: "a duplicated track keeps the plugin's setting (the AULowpass the step before added)",
  run: async (run) => {
    const original = trackAt(await run.bridge.getProject(), 0);
    const cutoff = await lowpassCutoff(run, original.name);
    const turned = Math.round(cutoff.least + (cutoff.most - cutoff.least) * TURNED_TO);
    run.show((await run.bridge.changeTrack({ type: "setPluginControls", track: original.name, place: FIRST_EFFECT, controls: `${cutoff.name} ${turned}` })).project);
    const { project: duplicated } = await sendHandStep(run.bridge, { type: "duplicateTrack", trackId: original.id });
    run.show(duplicated);
    const copy = trackAt(duplicated, 1);
    sure(copy.effects.includes(APPLES_LOWPASS), `the copy has no AULowpass: ${copy.effects.join(", ")}`);
    const copied = await lowpassCutoff(run, copy.name);
    run.note(`${cutoff.name}: turned to ${turned}, the copy's is ${copied.now}`);
    sure(Math.abs(copied.now - turned) <= Math.abs(turned) * KEPT_WITHIN + KEPT_WITHIN, `the copy's ${cutoff.name} is ${copied.now}, not ${turned}`);
    await run.picture("duplicated");
  },
};

function filterEverywhere(project: ProjectView, trackId: TrackId): string[] {
  const track = project.tracks.find((each) => each.id === trackId);
  const bus = project.buses.at(0);
  return [
    track?.effects.includes(SAWS_FILTER) ? null : "the track",
    bus?.effects.includes(SAWS_FILTER) ? null : "the bus",
    project.masterEffects.includes(SAWS_FILTER) ? null : "the master",
  ].filter((missing) => missing !== null);
}

const FILTERED_SONG = "smoke-filter";

const filterSurvivesSaveAndReopen: CheckStep = {
  name: "SAW's Filter on a track, a bus and the master is kept through save and reopen",
  run: async (run) => {
    const project = await freshProject(run);
    const track = await synthWithANote(run, project);
    const onTrack: EffectStrip = { strip: "track", track: track.id };
    await edited(run, { type: "addEffect", of: onTrack, pluginId: SAWS_FILTER });
    await turnedDown(run, onTrack);
    const { project: bussed } = await sendHandStep(run.bridge, { type: "newBus", trackIds: [track.id] });
    const bus = bussed.buses.at(0);
    sure(bus !== undefined, "no bus was made");
    await edited(run, { type: "addEffect", of: { strip: "bus", bus: bus.id }, pluginId: SAWS_FILTER });
    const filtered = await edited(run, { type: "addEffect", of: { strip: "master" }, pluginId: SAWS_FILTER });
    sure(filterEverywhere(filtered, track.id).length === 0, `the Filter is missing on ${filterEverywhere(filtered, track.id).join(", ")}`);
    await run.core.save(FILTERED_SONG);
    await freshProject(run);
    const opened = await run.core.open(FILTERED_SONG);
    sure(opened !== null && !asksFirst(opened), `"${FILTERED_SONG}" did not open`);
    run.show(opened.project);
    const missing = filterEverywhere(opened.project, track.id);
    sure(missing.length === 0, `after reopening, the Filter is missing on ${missing.join(", ")}`);
    await run.picture("filter-reopened");
  },
};

async function switchedEverywhere(run: CheckRun, project: ProjectView, on: boolean): Promise<void> {
  const strips: EffectStrip[] = [
    ...project.tracks.filter((track) => track.effects.includes(SAWS_FILTER)).map((track): EffectStrip => ({ strip: "track", track: track.id })),
    ...project.buses.filter((bus) => bus.effects.includes(SAWS_FILTER)).map((bus): EffectStrip => ({ strip: "bus", bus: bus.id })),
    { strip: "master" },
  ];
  for (const of of strips) await edited(run, { type: "switchEffect", of, place: 0, on });
}

const exportIsDarker: CheckStep = {
  name: "the export is darker with SAW's Filter than without it (the song the step before reopened)",
  run: async (run) => {
    const project = await run.bridge.getProject();
    const track = lastTrack(project);
    const filtered = stemOf(await run.core.exportMeasured("filter-on", false), track.name);
    await switchedEverywhere(run, project, false);
    const open = stemOf(await run.core.exportMeasured("filter-off", false), track.name);
    await switchedEverywhere(run, project, true);
    run.note(`brightness with the Filter ${filtered.brightness.toFixed(4)}, without ${open.brightness.toFixed(4)}`);
    sure(isDarker(filtered, open), `with the Filter ${JSON.stringify(filtered)}, without ${JSON.stringify(open)}`);
  },
};

const seventiethTrackMixesOnItsOwn: CheckStep = {
  name: "the 70th track of 70 is mixed on its own",
  run: async (run) => {
    const project = await freshProject(run);
    let tracks = project;
    while (tracks.tracks.length < TRACKS_PAST_THE_OLD_LIMIT) tracks = (await sendHandStep(run.bridge, { type: "addTrack", sound: SYNTH })).project;
    const last = lastTrack(tracks);
    await edited(run, { type: "addNote", trackId: last.id, pitch: MIDDLE_C, startTick: 0, durationTicks: tracks.ticksPerBar, velocity: LOUD });
    await edited(run, { type: "setTrackPan", trackId: last.id, pan: HARD_LEFT });
    const measured = await run.core.exportMeasured("seventy", false);
    const stem = stemOf(measured, last.name);
    run.note(`${stem.file}: left ${stem.left.toFixed(4)}, right ${stem.right.toFixed(6)}`);
    sure(isOnTheLeftAlone(stem), `${stem.file} is not on the left alone: ${JSON.stringify(stem)}`);
  },
};

const THREE_FOUR = { numerator: 3, denominator: 4 };
const TWELVE_BEATS_IN_FOUR_FOUR = 3;

const timeSignatureMovesNothing: CheckStep = {
  name: "a song exports the same after its time signature changes from 4/4 to 3/4",
  run: async (run) => {
    const track = await synthWithANote(run, await freshProject(run));
    const project = await edited(run, { type: "setLength", bars: TWELVE_BEATS_IN_FOUR_FOUR });
    const before = stemOf(await run.core.exportMeasured("in-4-4", false), track.name);
    const changed = await edited(run, { type: "setTimeSignature", timeSignature: THREE_FOUR });
    sure(changed.lengthTicks === project.lengthTicks, `${project.lengthBars} bars of 4/4 became ${changed.lengthBars} bars of 3/4, not ${project.lengthTicks / changed.ticksPerBar}`);
    const after = stemOf(await run.core.exportMeasured("in-3-4", false), track.name);
    run.note(`in 4/4 ${JSON.stringify(before)}, in 3/4 ${JSON.stringify(after)}`);
    sure(soundsTheSame(after, before), `in 4/4 ${JSON.stringify(before)}, in 3/4 ${JSON.stringify(after)}`);
    await run.picture("in-3-4");
  },
};

const oldProjectsOpen: CheckStep = {
  name: "projects saved by older versions of SAW open",
  run: async (run) => {
    const old = (await run.core.songs()).filter((name) => name.startsWith("old-"));
    sure(old.length > 0, "no old projects were given to open");
    const refused: string[] = [];
    for (const name of old) {
      const opened = await run.core.open(name).catch((error: unknown) => String(error));
      if (opened === null || typeof opened === "string" || asksFirst(opened)) refused.push(`${name}: ${String(opened)}`);
    }
    run.note(`opened ${old.length - refused.length} of ${old.length}`);
    sure(refused.length === 0, `did not open: ${refused.join("; ")}`);
  },
};

const tableReplyDraws: CheckStep = {
  name: "a reply with a table draws as a table",
  run: async (run) => {
    await freshProject(run);
    const before = run.page.tablesInChat();
    run.page.send(TABLE_ASKED);
    await run.waitFor("a table in the chat", () => run.page.tablesInChat() > before);
    await run.picture("chat-table");
  },
};

const mainScreenInEachTheme: CheckStep = {
  name: "the main screen in Dark and in Light",
  run: async (run) => {
    const was = await run.bridge.theme();
    try {
      for (const theme of ["dark", "light"] as const) {
        await run.bridge.setTheme(theme);
        await run.wait(THEME_DRAWN_WITHIN_MS);
        await run.picture(`main-${theme}`);
      }
    } finally {
      await run.bridge.setTheme(was);
    }
  },
};

const failsOnPurpose: CheckStep = {
  name: "this step fails on purpose",
  run: async (run) => {
    await run.waitFor("the chat box gone", () => !run.page.isDrawn(), 1_000);
  },
};

const hangs: CheckStep = {
  name: "this step hangs the page on purpose",
  run: async () => {
    let spins = 0;
    while (spins >= 0) spins = (spins + 1) % 1_000;
  },
};

export const SCRIPTS: Scripts = {
  smoke: [pageDraws, lowpassLoads, duplicateKeepsTheSetting, filterSurvivesSaveAndReopen, exportIsDarker, seventiethTrackMixesOnItsOwn, timeSignatureMovesNothing, oldProjectsOpen, tableReplyDraws, mainScreenInEachTheme],
  "fails-on-purpose": [pageDraws, failsOnPurpose],
  hangs: [pageDraws, hangs],
};
