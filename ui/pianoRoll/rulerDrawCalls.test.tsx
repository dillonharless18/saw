import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { useCanvasStandIn } from "../testing/canvasStandIn";
import { semitoneRows, type Meter, type TickRange, type Viewport } from "./geometry";
import { Ruler } from "./Ruler";

const THEME_TOKENS = ["--surface", "--cycle-region", "--cycle-region-off", "--cycle-bar-off", "--accent", "--text-muted", "--grid-bar-line", "--playhead"];

beforeEach(() => {
  for (const token of THEME_TOKENS) document.documentElement.style.setProperty(token, token.slice(2));
});
afterEach(() => {
  cleanup();
  for (const token of THEME_TOKENS) document.documentElement.style.removeProperty(token);
});

const FOUR_FOUR: Meter = { ticksPerBeat: 960, ticksPerBar: 3_840 };
const SEVEN_EIGHT: Meter = { ticksPerBeat: 480, ticksPerBar: 3_360 };
const bars = (count: number, meter: Meter = FOUR_FOUR) => count * meter.ticksPerBar;

const view = (startTick: number, endTick: number): Viewport => ({
  startTick,
  endTick,
  rows: semitoneRows({ lowPitch: 48, highPitch: 71 }),
  width: 768,
  height: 480,
});

interface Drawn {
  viewport: Viewport | null;
  meter?: Meter;
  playheadTick?: number;
  cycle?: TickRange;
  cycleOn?: boolean;
}

describe("the ruler's drawing calls", () => {
  let frame: string[] = [];
  const shown = (value: unknown) => (Array.isArray(value) ? JSON.stringify(value) : String(value));
  useCanvasStandIn(
    (method, args) => {
      if (method === "setTransform") frame = [];
      frame.push(`${method}(${args.map(shown).join(", ")})`);
    },
    (property, value) => {
      frame.push(`${property} = ${shown(value)}`);
    },
  );

  function rulerOf({ viewport, meter = FOUR_FOUR, playheadTick = 1_000, cycle = { startTick: 960, endTick: 4_800 }, cycleOn = true }: Drawn, themeVersion = 0) {
    return (
      <Ruler
        viewport={viewport}
        gutter={44}
        meter={meter}
        playheadTick={playheadTick}
        cycle={cycle}
        cycleOn={cycleOn}
        lengthTicks={bars(64)}
        grid={240}
        themeVersion={themeVersion}
        onSeek={() => {}}
        onCycleDrag={() => {}}
        onCycle={() => {}}
      />
    );
  }

  function drawRuler(drawn: Drawn) {
    frame = [];
    render(rulerOf(drawn));
    return frame;
  }

  it("draws a number on every bar and a tick on every beat when beats are wide", () => {
    expect(drawRuler({ viewport: view(0, bars(2)) })).toMatchSnapshot();
  });

  it("draws a number on every bar and no beat ticks when beats are too close", () => {
    const viewport = view(0, bars(20, SEVEN_EIGHT));
    expect(drawRuler({ viewport, meter: SEVEN_EIGHT, cycle: { startTick: 0, endTick: bars(4, SEVEN_EIGHT) } })).toMatchSnapshot();
  });

  it("numbers every 2nd bar when bars are narrow", () => {
    expect(drawRuler({ viewport: view(0, bars(40)), playheadTick: bars(10) })).toMatchSnapshot();
  });

  it("numbers every 4th bar when bars are narrower still", () => {
    expect(drawRuler({ viewport: view(0, bars(64)), cycle: { startTick: bars(8), endTick: bars(16) } })).toMatchSnapshot();
  });

  it("draws a cycle that runs past the view's right edge", () => {
    expect(drawRuler({ viewport: view(0, bars(2)), cycle: { startTick: bars(1), endTick: bars(4) } })).toMatchSnapshot();
  });

  it("draws the cycle in the usual colours when it is on", () => {
    const frame = drawRuler({ viewport: view(0, bars(2)) });
    expect(frame[frame.indexOf("fillStyle = cycle-region") + 1]).toBe("fillRect(96, 0, 384, 22)");
    expect(frame[frame.indexOf("fillStyle = accent") + 1]).toBe("fillRect(96, 19, 384, 3)");
    expect(frame).not.toContain("fillStyle = cycle-region-off");
    expect(frame).not.toContain("fillStyle = cycle-bar-off");
  });

  it("draws the cycle's range faint, where it was, when the cycle is off", () => {
    const frame = drawRuler({ viewport: view(0, bars(2)), cycleOn: false });
    const shadeAt = frame.indexOf("fillStyle = cycle-region-off");
    const barAt = frame.indexOf("fillStyle = cycle-bar-off");
    expect(frame[shadeAt + 1]).toBe("fillRect(96, 0, 384, 22)");
    expect(frame[barAt + 1]).toBe("fillRect(96, 19, 384, 3)");
    expect(frame).not.toContain("fillStyle = cycle-region");
    expect(frame).not.toContain("fillStyle = accent");
  });

  it("redraws when only the cycle is turned off", () => {
    const { rerender } = render(rulerOf({ viewport: view(0, bars(2)) }));
    frame = [];
    rerender(rulerOf({ viewport: view(0, bars(2)), cycleOn: false }));
    expect(frame).toContain("fillStyle = cycle-region-off");
  });

  it("draws the playhead's marker at the middle of a beat", () => {
    expect(drawRuler({ viewport: view(0, bars(2)), playheadTick: 4_321 })).toMatchSnapshot();
  });

  it("draws a scrolled view, with the cycle and playhead left of the grid clipped off", () => {
    expect(drawRuler({ viewport: view(1_900, 1_900 + bars(2)), playheadTick: 500, cycle: { startTick: 0, endTick: 2_880 } })).toMatchSnapshot();
  });

  it("draws nothing until the roll has been measured", () => {
    expect(drawRuler({ viewport: null })).toEqual([]);
  });

  it("does not redraw for a fresh viewport and meter that hold the same view", () => {
    const { rerender } = render(rulerOf({ viewport: view(0, bars(2)) }));
    frame = [];
    rerender(rulerOf({ viewport: view(0, bars(2)), meter: { ...FOUR_FOUR }, cycle: { startTick: 960, endTick: 4_800 } }));
    expect(frame).toEqual([]);
  });

  it("redraws in the new colours when the theme changes", () => {
    const { rerender } = render(rulerOf({ viewport: view(0, bars(2)) }));
    document.documentElement.style.setProperty("--surface", "dark-surface");
    frame = [];
    rerender(rulerOf({ viewport: view(0, bars(2)) }, 1));
    expect(frame.slice(0, 3)).toEqual(["setTransform(1, 0, 0, 1, 0, 0)", "fillStyle = dark-surface", "fillRect(0, 0, 812, 22)"]);
  });

  it("sizes the canvas for the screen's pixel ratio and scales its drawing to match", () => {
    const original = window.devicePixelRatio;
    Object.defineProperty(window, "devicePixelRatio", { value: 2, configurable: true });
    try {
      const drawn = drawRuler({ viewport: view(0, bars(2)) });
      const canvas = document.querySelector("canvas")!;
      expect([canvas.width, canvas.height]).toEqual([(768 + 44) * 2, 22 * 2]);
      expect(drawn[0]).toBe("setTransform(2, 0, 0, 2, 0, 0)");
    } finally {
      Object.defineProperty(window, "devicePixelRatio", { value: original, configurable: true });
    }
  });
});
