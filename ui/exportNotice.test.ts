import { describe, expect, it } from "vitest";

import type { ExportFinished, ExportProgress } from "./bridge";
import { EXPORT_AT_REST, exportStep, type ExportEvent, type ExportNotice } from "./exportNotice";
import { emptied, noticeAfter, said, type Notice, type NoticeEvent } from "./notice";

const onBass: ExportProgress = { now: "Exporting to “Song Export”: “02 Bass.wav”, 3 of 5…", still: "Still exporting to “Song Export”, on “02 Bass.wav”, 3 of 5…" };
const onMix: ExportProgress = { now: "Exporting to “Song Export”: “Song Mix.wav”, 5 of 5…", still: "Still exporting to “Song Export”, on “Song Mix.wav”, 5 of 5…" };
const EXPORTING = "Exporting to “Song Export”…";
const DONE = "Exported “Song.mid” and 3 stems to “Song Export”: drag them into Logic at bar 1.";
const SHOWN = "/Music/Song Export/Song.mid";
const done: ExportFinished = { words: DONE, inFinder: SHOWN };
const failed: ExportFinished = { words: "Could not export “Song”: the export stopped unexpectedly: the disk went away", inFinder: null };
const PLUGIN_STOPPED = "The plugin on “Keys” stopped.";

type Step =
  | ExportEvent
  | { readonly kind: "start" }
  | { readonly kind: "reply"; readonly exporting: string | null }
  | { readonly kind: "line"; readonly event: NoticeEvent };

interface Run {
  readonly state: ExportNotice;
  readonly line: Notice | null;
  readonly timing: boolean;
}

const startedAt: Run = { state: EXPORT_AT_REST, line: null, timing: false };

function eventOf(step: Step, run: Run, newsAtStart: number): ExportEvent {
  if (step.kind === "start") return { kind: "started" };
  if (step.kind === "reply") return { kind: "replied", newsBefore: newsAtStart, exporting: step.exporting };
  if (step.kind === "longWhile" && !run.timing) throw new Error("the long-while timer fired without being started");
  return step as ExportEvent;
}

function after(steps: readonly Step[]): Run {
  let run = startedAt;
  let newsAtStart = 0;
  for (const step of steps) {
    if (step.kind === "line") {
      run = { ...run, line: noticeAfter(run.line, step.event) };
      continue;
    }
    if (step.kind === "start") newsAtStart = run.state.news;
    const { next, action } = exportStep(run.state, eventOf(step, run, newsAtStart));
    const timing = action.timer === "start" ? true : action.timer === "stop" ? false : run.timing;
    run = { state: next, line: action.tell ? noticeAfter(run.line, action.tell) : run.line, timing };
  }
  return run;
}

const start: Step = { kind: "start" };
const reply = (exporting: string | null): Step => ({ kind: "reply", exporting });
const progress = (told: ExportProgress): Step => ({ kind: "progress", told });
const longWhile: Step = { kind: "longWhile" };
const finished = (ended: ExportFinished): Step => ({ kind: "finished", ended });
const otherSays = (words: string): Step => ({ kind: "line", event: said("plugin stopped", words) });
const dismissed: Step = { kind: "line", event: emptied };

const showInFinder = (run: Run) => (run.line?.action?.type === "showInFinder" ? run.line.action.path : null);

const lines: [string, Step[], string | null][] = [
  ["says it is exporting once the export replies", [start, reply(EXPORTING)], EXPORTING],
  ["says nothing when the panel is cancelled", [start, reply(null)], null],
  ["says which file the export is on as it goes", [start, reply(EXPORTING), progress(onBass)], onBass.now],
  ["keeps the file it is on when that word comes before the reply", [start, progress(onBass), reply(EXPORTING)], onBass.now],
  ["says it is still working after a long while, and on which file", [start, reply(EXPORTING), progress(onBass), longWhile], onBass.still],
  ["keeps saying still once a long while has passed", [start, progress(onBass), longWhile, progress(onMix)], onMix.still],
  ["leaves a notice from something else in place of the file it is on", [start, reply(EXPORTING), otherSays(PLUGIN_STOPPED), progress(onBass)], PLUGIN_STOPPED],
  ["does not bring the file it is on back once dismissed", [start, reply(EXPORTING), dismissed, progress(onBass)], null],
  ["covers another notice when an export starts after it", [otherSays(PLUGIN_STOPPED), start, reply(EXPORTING)], EXPORTING],
  ["covers another notice with the first file when nothing was said yet", [otherSays(PLUGIN_STOPPED), start, progress(onBass)], onBass.now],
  ["replaces the file it is on with the finished words", [start, reply(EXPORTING), progress(onBass), finished(done)], DONE],
  ["keeps the finished words when the reply comes after the finish", [start, finished(done), reply(EXPORTING)], DONE],
  ["says why a failed export failed", [start, progress(onBass), finished(failed)], failed.words],
  ["starts afresh for a second export", [start, reply(EXPORTING), finished(done), start, reply(EXPORTING)], EXPORTING],
  ["shows a second export's progress over the first one's finish", [start, finished(done), start, reply(EXPORTING), progress(onBass)], onBass.now],
  ["leaves the finished words when news of the last export comes late, with no export started", [start, finished(done), progress(onBass)], DONE],
  ["shows late news on an empty line", [start, finished(done), dismissed, progress(onBass)], onBass.now],
];

describe("the export's words on the notice line", () => {
  it.each(lines)("%s", (_rule, steps, words) => {
    expect(after(steps).line?.words ?? null).toBe(words);
  });
});

describe("Show in Finder on the export's notice", () => {
  it("comes with finished words that have a file to show", () => {
    expect(showInFinder(after([start, progress(onBass), finished(done)]))).toBe(SHOWN);
  });

  it("does not come with a failure", () => {
    expect(showInFinder(after([start, progress(onBass), finished(failed)]))).toBeNull();
  });

  it("goes with the finished words when a second export starts", () => {
    expect(showInFinder(after([start, finished(done), start, reply(EXPORTING)]))).toBeNull();
  });
});

describe("the long-while timer", () => {
  it("starts with the first word of progress, and once only", () => {
    const first = exportStep(EXPORT_AT_REST, { kind: "progress", told: onBass });
    expect(first.action.timer).toBe("start");
    expect(exportStep(first.next, { kind: "progress", told: onMix }).action.timer).toBe("leave");
  });

  it("starts when the reply says what is being exported", () => {
    expect(after([start, reply(EXPORTING)]).timing).toBe(true);
  });

  it("does not start for a cancelled panel, or a reply overtaken by news", () => {
    expect(after([start, reply(null)]).timing).toBe(false);
    expect(after([start, finished(done), reply(EXPORTING)]).timing).toBe(false);
  });

  it("stops with the finish, which forgets the long while for the next export", () => {
    const run = after([start, progress(onBass), longWhile, finished(done)]);
    expect(run.timing).toBe(false);
    expect(after([start, progress(onBass), longWhile, finished(done), start, progress(onMix)]).line?.words).toBe(onMix.now);
  });

  it("is not started again once it has fired, until the finish", () => {
    const fired = after([start, progress(onBass), longWhile]);
    expect(exportStep(fired.state, { kind: "progress", told: onMix }).action.timer).toBe("leave");
  });

  it("firing with no progress yet says nothing", () => {
    expect(after([start, reply(EXPORTING), longWhile]).line?.words).toBe(EXPORTING);
  });
});
