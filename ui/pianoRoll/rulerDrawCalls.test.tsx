import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { useCanvasStandIn } from "../testing/canvasStandIn";
import { semitoneRows, type Meter, type TickRange, type Viewport } from "./geometry";
import { Ruler } from "./Ruler";

const THEME_TOKENS = ["--surface", "--loop-region", "--accent", "--text-muted", "--grid-bar-line", "--playhead"];

beforeEach(() => {
  for (const token of THEME_TOKENS) document.documentElement.style.setProperty(token, token.slice(2));
});
afterEach(() => {
  cleanup();
  for (const token of THEME_TOKENS) document.documentElement.style.removeProperty(token);
});

const FOUR_FOUR: Meter = { ticksPerBeat: 960, ticksPerBar: 3_840 };
const SEVEN_EIGHT: Meter = { ticksPerBeat: 480, ticksPerBar: 3_360 };
const BARS = (count: number, meter: Meter = FOUR_FOUR) => count * meter.ticksPerBar;

const view = (startTick: number, endTick: number): Viewport => ({
  startTick,
  endTick,
  rows: semitoneRows({ lowPitch: 48, highPitch: 71 }),
  width: 768,
  height: 480,
});

interface Drawn {
  viewport: Viewport;
  meter?: Meter;
  playheadTick?: number;
  loop?: TickRange;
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

  function drawRuler({ viewport, meter = FOUR_FOUR, playheadTick = 1_000, loop = { startTick: 960, endTick: 4_800 } }: Drawn) {
    frame = [];
    render(
      <Ruler
        viewport={viewport}
        gutter={44}
        meter={meter}
        playheadTick={playheadTick}
        loop={loop}
        lengthTicks={BARS(64)}
        grid={240}
        themeVersion={0}
        onSeek={() => {}}
        onLoopDrag={() => {}}
        onLoop={() => {}}
      />,
    );
    return frame;
  }

  it("draws a number on every bar and a tick on every beat when beats are wide", () => {
    expect(drawRuler({ viewport: view(0, BARS(2)) })).toMatchSnapshot();
  });

  it("draws a number on every bar and no beat ticks when beats are too close", () => {
    const viewport = view(0, BARS(20, SEVEN_EIGHT));
    expect(drawRuler({ viewport, meter: SEVEN_EIGHT, loop: { startTick: 0, endTick: BARS(4, SEVEN_EIGHT) } })).toMatchSnapshot();
  });

  it("numbers every 2nd bar when bars are narrow", () => {
    expect(drawRuler({ viewport: view(0, BARS(40)), playheadTick: BARS(10) })).toMatchSnapshot();
  });

  it("numbers every 4th bar when bars are narrower still", () => {
    expect(drawRuler({ viewport: view(0, BARS(64)), loop: { startTick: BARS(8), endTick: BARS(16) } })).toMatchSnapshot();
  });

  it("draws a loop that runs past the view's right edge", () => {
    expect(drawRuler({ viewport: view(0, BARS(2)), loop: { startTick: BARS(1), endTick: BARS(4) } })).toMatchSnapshot();
  });

  it("draws the playhead's marker at the middle of a beat", () => {
    expect(drawRuler({ viewport: view(0, BARS(2)), playheadTick: 4_321 })).toMatchSnapshot();
  });

  it("draws a scrolled view, with the loop and playhead left of the grid clipped off", () => {
    expect(drawRuler({ viewport: view(1_900, 1_900 + BARS(2)), playheadTick: 500, loop: { startTick: 0, endTick: 2_880 } })).toMatchSnapshot();
  });

  it("draws nothing until the roll has been measured", () => {
    frame = [];
    render(
      <Ruler
        viewport={null}
        gutter={44}
        meter={FOUR_FOUR}
        playheadTick={0}
        loop={{ startTick: 0, endTick: 3_840 }}
        lengthTicks={BARS(4)}
        grid={240}
        themeVersion={0}
        onSeek={() => {}}
        onLoopDrag={() => {}}
        onLoop={() => {}}
      />,
    );
    expect(frame).toEqual([]);
  });

  it("sizes the canvas for the screen's pixel ratio and scales its drawing to match", () => {
    const original = window.devicePixelRatio;
    Object.defineProperty(window, "devicePixelRatio", { value: 2, configurable: true });
    try {
      const drawn = drawRuler({ viewport: view(0, BARS(2)) });
      const canvas = document.querySelector("canvas")!;
      expect([canvas.width, canvas.height]).toEqual([(768 + 44) * 2, 22 * 2]);
      expect(drawn[0]).toBe("setTransform(2, 0, 0, 2, 0, 0)");
    } finally {
      Object.defineProperty(window, "devicePixelRatio", { value: original, configurable: true });
    }
  });
});
