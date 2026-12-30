import { describe, expect, it } from "vitest";

import { createFakeBridge } from "../testing/fakeBridge";
import { project } from "../testing/rollFixture";
import { type CheckReport, type CheckShell, type CheckStep, WRITTEN_OUTSIDE_THE_FOLDER, STEP_MS, pictureMatchesPage, pictureNameOf, playScript } from "./checkRun";
import { controlRead, isDarker, isOnTheLeftAlone, soundsTheSame } from "./scripts";

function shellFor(script: string, { outOfTime = () => new Promise<never>(() => {}) }: { outOfTime?: CheckShell["outOfTime"] } = {}) {
  const happened: string[] = [];
  let clock = 0;
  const shell: CheckShell = {
    core: {
      script: async () => script,
      keepPicture: async (name) => {
        happened.push(`picture ${name}`);
        return { width: 2400, height: 1536 };
      },
      writeReport: async (report) => {
        happened.push(`report ${(JSON.parse(report) as CheckReport).passed ? "passed" : "failed"}`);
      },
      save: async () => ({ project, name: "song" }),
      open: async () => null,
      songs: async () => [],
      exportMeasured: async () => [],
      done: async () => {
        happened.push("done");
      },
    },
    page: { isDrawn: () => true, sizes: () => ({ innerWidth: 1200, innerHeight: 768, pageWidth: 1200, pageHeight: 768, drawnHeight: 768, pixelRatio: 2 }), send: () => {}, tablesInChat: () => 0 },
    bridge: createFakeBridge(project),
    show: () => {},
    wait: async () => {},
    outOfTime,
    now: () => (clock += 10),
    builtFrom: "10bb50e",
  };
  return { shell, happened };
}

const step = (name: string, run: CheckStep["run"] = async () => {}): CheckStep => ({ name, run });
const failing = (name: string) => step(name, async () => Promise.reject(new Error(`${name} went wrong`)));

describe("playing a check script", () => {
  it("plays every step in order, writes a passing report, then quits", async () => {
    const { shell, happened } = shellFor("smoke");
    const played: string[] = [];

    const report = await playScript(shell, { smoke: [step("one", async () => void played.push("one")), step("two", async () => void played.push("two"))] });

    expect(played).toEqual(["one", "two"]);
    expect(report).toMatchObject({ script: "smoke", builtFrom: "10bb50e", passed: true, failure: null, writtenOutsideTheFolder: WRITTEN_OUTSIDE_THE_FOLDER });
    expect(report.steps.map(({ name, passed }) => [name, passed])).toEqual([
      ["one", true],
      ["two", true],
    ]);
    expect(happened).toEqual(["report passed", "done"]);
  });

  it("stops at the first step that fails, pictures the window as it was, and fails the run", async () => {
    const { shell, happened } = shellFor("smoke");
    const played: string[] = [];

    const report = await playScript(shell, { smoke: [failing("The Filter is kept!"), step("after", async () => void played.push("after"))] });

    expect(played).toEqual([]);
    expect(report.passed).toBe(false);
    expect(report.failure).toBe('"The Filter is kept!" failed: The Filter is kept! went wrong');
    expect(report.steps[0]).toMatchObject({ passed: false, pictures: ["failed-the-filter-is-kept"] });
    expect(happened).toEqual(["picture failed-the-filter-is-kept", "report failed", "done"]);
  });

  it("fails a step that runs out of time", async () => {
    const { shell } = shellFor("smoke", { outOfTime: (ms) => Promise.reject(new Error(`not done within ${ms / 1000} s`)) });

    const report = await playScript(shell, { smoke: [step("never ends", () => new Promise(() => {}))] });

    expect(report.failure).toBe(`"never ends" failed: not done within ${STEP_MS / 1000} s`);
  });

  it("keeps a step's notes and pictures in the report, with its time", async () => {
    const { shell } = shellFor("smoke");

    const report = await playScript(shell, {
      smoke: [
        step("notes", async (run) => {
          run.note("sizes 1200x800");
          await run.picture("launch");
        }),
      ],
    });

    expect(report.steps[0]).toMatchObject({ notes: ["sizes 1200x800"], pictures: ["launch"] });
    expect(report.steps[0]?.ms).toBeGreaterThan(0);
  });

  it("fails a run whose script is unknown, and still quits", async () => {
    const { shell, happened } = shellFor("nonesuch");

    const report = await playScript(shell, { smoke: [step("one")] });

    expect(report.failure).toBe('there is no script called "nonesuch"; there are smoke');
    expect(happened).toEqual(["report failed", "done"]);
  });

  it("says which commit it checked even when the script cannot be read", async () => {
    const { shell } = shellFor("smoke");
    shell.core.script = () => Promise.reject(new Error("no script given"));

    const report = await playScript(shell, { smoke: [step("one")] });

    expect(report).toMatchObject({ builtFrom: "10bb50e", passed: false, failure: "no script given" });
  });

  it("quits even when the report cannot be written", async () => {
    const { shell, happened } = shellFor("smoke");
    shell.core.writeReport = () => Promise.reject(new Error("disk full"));

    await expect(playScript(shell, { smoke: [step("one")] })).rejects.toThrow("disk full");
    expect(happened).toEqual(["done"]);
  });

  it("waits for the page, and fails when it does not come", async () => {
    const { shell } = shellFor("smoke");

    const report = await playScript(shell, { smoke: [step("waits", (run) => run.waitFor("a button", () => false, 300))] });

    expect(report.failure).toBe('"waits" failed: a button: not within 0.3 s');
  });

  it("hands a step the size of the picture it kept", async () => {
    const { shell } = shellFor("smoke");
    const sizes: unknown[] = [];

    await playScript(shell, { smoke: [step("pictured", async (run) => void sizes.push(await run.picture("launch")))] });

    expect(sizes).toEqual([{ width: 2400, height: 1536 }]);
  });

  it("matches a picture to the page only when it is the page's size at the page's pixel ratio", () => {
    const page = { innerWidth: 1200, innerHeight: 768, pageWidth: 1200, pageHeight: 768, drawnHeight: 768, pixelRatio: 2 };

    expect(pictureMatchesPage({ width: 2400, height: 1536 }, page)).toBe(true);
    expect(pictureMatchesPage({ width: 2400, height: 1600 }, page)).toBe(false);
    expect(pictureMatchesPage({ width: 2400, height: 1472 }, page)).toBe(false);
    expect(pictureMatchesPage({ width: 1200, height: 768 }, page)).toBe(false);
    expect(pictureMatchesPage({ width: 1200, height: 768 }, { ...page, pixelRatio: 1 })).toBe(true);
  });

  it("names pictures plainly", () => {
    expect(pictureNameOf("SAW's Filter: on a track, a bus & the master")).toBe("saw-s-filter-on-a-track-a-bus-the-master");
  });
});

const measured = (left: number, right: number, brightness: number) => ({ file: "02 Synth.wav", peak: Math.max(left, right), left, right, brightness });

describe("judging an export", () => {
  it("calls a filtered stem darker only when it is clearly less bright and both were heard", () => {
    expect(isDarker(measured(0.2, 0.2, 0.01), measured(0.3, 0.3, 0.1))).toBe(true);
    expect(isDarker(measured(0.2, 0.2, 0.09), measured(0.3, 0.3, 0.1))).toBe(false);
    expect(soundsTheSame(measured(0.3, 0.3, 0.1), measured(0.3, 0.3, 0.1))).toBe(true);
    expect(soundsTheSame(measured(0.2, 0.3, 0.1), measured(0.3, 0.3, 0.1))).toBe(false);
    expect(soundsTheSame(measured(0, 0, 0), measured(0, 0, 0))).toBe(false);
    expect(isDarker(measured(0, 0, 0), measured(0.3, 0.3, 0.1))).toBe(false);
  });

  it("calls a stem on the left alone when the right is a hundred times quieter", () => {
    expect(isOnTheLeftAlone(measured(0.2, 0.001, 0.1))).toBe(true);
    expect(isOnTheLeftAlone(measured(0.2, 0.05, 0.1))).toBe(false);
    expect(isOnTheLeftAlone(measured(0, 0, 0))).toBe(false);
  });
});

describe("reading a plugin's controls", () => {
  const words = "Cutoff Frequency: 10 to 22050 Hz, now 6900\nResonance: -20 to 40 dB, now 0";

  it("finds the control wanted, with its range and where it is now", () => {
    expect(controlRead(words, /cutoff/i)).toEqual({ name: "Cutoff Frequency", least: 10, most: 22050, now: 6900 });
    expect(controlRead(words, /resonance/i)).toEqual({ name: "Resonance", least: -20, most: 40, now: 0 });
  });

  it("finds nothing when no control is named so", () => {
    expect(controlRead(words, /drive/i)).toBeNull();
  });
});
