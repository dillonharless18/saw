import type { AskFirst, Bridge, NamedProject, OpenedProject, ProjectView } from "../bridge";

export const STEP_MS = 60_000;
export const WRITTEN_OUTSIDE_THE_FOLDER = [
  "~/Library/Application Support/com.saw.app.check",
  "~/Library/WebKit/com.saw.app.check",
  "~/Library/Preferences/com.saw.app.check.plist",
];
const LOOK_EVERY_MS = 100;

export interface Measured {
  file: string;
  peak: number;
  left: number;
  right: number;
  brightness: number;
}

export interface PictureSize {
  width: number;
  height: number;
}

export interface CheckCore {
  script: () => Promise<string>;
  keepPicture: (name: string) => Promise<PictureSize>;
  writeReport: (report: string) => Promise<void>;
  save: (name: string) => Promise<NamedProject>;
  open: (name: string) => Promise<OpenedProject | AskFirst | null>;
  songs: () => Promise<string[]>;
  exportMeasured: (name: string, includeSilent: boolean) => Promise<Measured[]>;
  done: () => Promise<void>;
}

export interface PageSizes {
  innerWidth: number;
  innerHeight: number;
  pageWidth: number;
  pageHeight: number;
  drawnHeight: number;
  pixelRatio: number;
}

export interface CheckPage {
  isDrawn: () => boolean;
  sizes: () => PageSizes;
  send: (words: string) => void;
  tablesInChat: () => number;
}

export interface CheckShell {
  core: CheckCore;
  page: CheckPage;
  bridge: Bridge;
  show: (project: ProjectView) => void;
  wait: (ms: number) => Promise<void>;
  outOfTime: (ms: number) => Promise<never>;
  now: () => number;
  builtFrom: string;
}

export interface CheckRun extends CheckShell {
  picture: (name: string) => Promise<PictureSize>;
  note: (line: string) => void;
  waitFor: (what: string, test: () => boolean, ms?: number) => Promise<void>;
}

export interface CheckStep {
  name: string;
  run: (run: CheckRun) => Promise<void>;
}

export type Scripts = Readonly<Record<string, readonly CheckStep[]>>;

export interface StepReport {
  name: string;
  passed: boolean;
  ms: number;
  failure: string | null;
  pictures: string[];
  notes: string[];
}

export interface CheckReport {
  script: string;
  builtFrom: string;
  passed: boolean;
  ms: number;
  failure: string | null;
  steps: StepReport[];
  writtenOutsideTheFolder: string[];
}

export function pictureNameOf(words: string): string {
  return words
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60);
}

export function pictureMatchesPage(picture: PictureSize, page: PageSizes): boolean {
  return picture.width === page.innerWidth * page.pixelRatio && picture.height === page.innerHeight * page.pixelRatio;
}

export function failureOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function runFor(shell: CheckShell, step: StepReport): CheckRun {
  const waitFor = async (what: string, test: () => boolean, ms = STEP_MS / 2) => {
    for (let waited = 0; waited < ms; waited += LOOK_EVERY_MS) {
      if (test()) return;
      await shell.wait(LOOK_EVERY_MS);
    }
    if (!test()) throw new Error(`${what}: not within ${ms / 1000} s`);
  };
  return {
    ...shell,
    picture: async (name) => {
      const size = await shell.core.keepPicture(name);
      step.pictures.push(name);
      return size;
    },
    note: (line) => step.notes.push(line),
    waitFor,
  };
}

async function played(shell: CheckShell, step: CheckStep): Promise<StepReport> {
  const report: StepReport = { name: step.name, passed: false, ms: 0, failure: null, pictures: [], notes: [] };
  const started = shell.now();
  try {
    await Promise.race([step.run(runFor(shell, report)), shell.outOfTime(STEP_MS)]);
    report.passed = true;
  } catch (error) {
    report.failure = failureOf(error);
    const picture = `failed-${pictureNameOf(step.name)}`;
    await shell.core.keepPicture(picture).then(
      () => report.pictures.push(picture),
      (pictureFailed) => report.notes.push(`no picture: ${failureOf(pictureFailed)}`),
    );
  }
  report.ms = shell.now() - started;
  return report;
}

interface StepsOutcome {
  steps: StepReport[];
  failure: string | null;
}

async function stepsPlayed(shell: CheckShell, steps: readonly CheckStep[]): Promise<StepsOutcome> {
  const reports: StepReport[] = [];
  for (const step of steps) {
    const done = await played(shell, step);
    reports.push(done);
    if (!done.passed) return { steps: reports, failure: `"${done.name}" failed: ${done.failure}` };
  }
  return { steps: reports, failure: null };
}

const noScriptCalled = (script: string, scripts: Scripts): StepsOutcome => ({
  steps: [],
  failure: `there is no script called "${script}"; there are ${Object.keys(scripts).join(", ")}`,
});

const checkReport = (shell: CheckShell, script: string, ms: number, { steps, failure }: StepsOutcome): CheckReport => ({
  script,
  builtFrom: shell.builtFrom,
  passed: failure === null,
  ms,
  failure,
  steps,
  writtenOutsideTheFolder: WRITTEN_OUTSIDE_THE_FOLDER,
});

async function reportOf(shell: CheckShell, scripts: Scripts): Promise<CheckReport> {
  const started = shell.now();
  const script = await shell.core.script();
  const ran = Object.hasOwn(scripts, script) ? await stepsPlayed(shell, scripts[script]) : noScriptCalled(script, scripts);
  return checkReport(shell, script, shell.now() - started, ran);
}

export async function playScript(shell: CheckShell, scripts: Scripts): Promise<CheckReport> {
  let report: CheckReport;
  try {
    report = await reportOf(shell, scripts);
  } catch (error) {
    report = checkReport(shell, "", 0, { steps: [], failure: failureOf(error) });
  }
  try {
    await shell.core.writeReport(JSON.stringify(report, null, 2));
  } finally {
    await shell.core.done();
  }
  return report;
}
