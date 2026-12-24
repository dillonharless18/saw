import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { KNOB_TRAVEL_PX } from "./sliderSteps";
import type { CurvePoint, EditCommand, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { declares } from "./testing/themeRules";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const mixed: ProjectView = {
  ...project,
  tracks: [track(1, "Synth", { pan: -30 }), track(2, "Snare", { sound: "drums", pan: 30 }), track(3, "Bass", { pan: 0 })],
};

const mixedBy = (command: EditCommand): ProjectView => ({
  ...mixed,
  tracks: mixed.tracks.map((each) => {
    if (command.type === "setTrackPan" && command.trackId === each.id) return { ...each, pan: command.pan };
    return each;
  }),
});

function renderApp() {
  const bridge = createFakeBridge(mixed);
  bridge.respond = (command) => ({ project: mixedBy(command), notes: [] });
  return renderLoaded(<App bridge={bridge} />);
}

const slider = (name: string) => screen.getByRole("slider", { name });
const readoutOf = (name: string) => slider(name).closest(".labelled-slider")?.querySelector(".slider-readout") ?? null;
const shownBeside = (name: string) => readoutOf(name)?.textContent ?? null;

const captionOf = (name: string) => slider(name).closest(".labelled-knob")?.querySelector(".knob-label") ?? null;
const shownByKnob = (name: string) => captionOf(name)?.textContent ?? null;
const STARTED_AT_Y = 400;
const panDraggedBy = (pan: number) => ({ clientY: STARTED_AT_Y - (pan * KNOB_TRAVEL_PX) / 200 });

describe("each mix slider shows its value beside it", () => {
  it("shows every track's volume beside its fader, and tells each pan knob's value on its hover text and to screen readers", async () => {
    await renderApp();

    expect(shownBeside("Synth: volume")).toBe("0.0 dB");
    expect(slider("Synth: pan").getAttribute("aria-valuetext")).toBe("L30");
    expect(slider("Synth: pan").title).toMatch(/: L30\./);
    expect(slider("Snare: pan").getAttribute("aria-valuetext")).toBe("R30");
    expect(slider("Bass: pan").getAttribute("aria-valuetext")).toBe("C");
    expect(shownByKnob("Synth: pan")).toBe("Pan");
  });

  it("shows a knob's value in place of its label while the pointer is on it or it has the keyboard", async () => {
    await renderApp();

    await act(async () => {
      fireEvent.mouseEnter(slider("Synth: pan").closest(".labelled-knob") as HTMLElement);
    });
    expect(shownByKnob("Synth: pan")).toBe("L30");
    await act(async () => {
      fireEvent.mouseLeave(slider("Synth: pan").closest(".labelled-knob") as HTMLElement);
    });
    expect(shownByKnob("Synth: pan")).toBe("Pan");

    await act(async () => slider("Snare: pan").focus());
    expect(shownByKnob("Snare: pan")).toBe("R30");
    await act(async () => slider("Snare: pan").blur());
    expect(shownByKnob("Snare: pan")).toBe("Pan");
  });

  it("shows the Master row's volume", async () => {
    await renderApp();

    expect(shownBeside("Master: volume")).toBe("0.0 dB");
  });

  it("follows the pan while it is dragged, before the project catches up", async () => {
    await renderApp();

    await act(async () => {
      fireEvent.mouseDown(slider("Bass: pan"), { button: 0, clientY: STARTED_AT_Y });
    });
    expect(shownByKnob("Bass: pan")).toBe("C");

    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, ...panDraggedBy(-60) });
    });
    expect(shownByKnob("Bass: pan")).toBe("L60");

    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, ...panDraggedBy(40) });
    });
    expect(shownByKnob("Bass: pan")).toBe("R40");

    await act(async () => {
      fireEvent.mouseUp(window, { button: 0 });
    });
    expect(slider("Bass: pan").getAttribute("aria-valuetext")).toBe("R40");
    expect(shownByKnob("Bass: pan")).toBe("Pan");
  });

  it("follows a key press", async () => {
    await renderApp();

    await act(async () => slider("Bass: pan").focus());
    await act(async () => {
      fireEvent.keyDown(slider("Bass: pan"), { key: "ArrowRight" });
    });

    expect(shownByKnob("Bass: pan")).toBe("R1");
  });

  it("follows a curve that sets the value, as the playhead moves", async () => {
    const BAR = project.ticksPerBar;
    const ramp = (from: number, to: number): CurvePoint[] => [
      { tick: BAR, value: from },
      { tick: 2 * BAR, value: to },
    ];
    const bridge = createFakeBridge({
      ...mixed,
      tracks: [track(1, "Synth", { panCurve: ramp(-100, 100) })],
      masterVolumeCurve: ramp(20, 80),
    });
    await renderLoaded(<App bridge={bridge} />);

    const told = (name: string) => slider(name).getAttribute("aria-valuetext");
    expect(told("Synth: pan")).toBe("L100");
    expect(shownBeside("Master: volume")).toBe("−28.0 dB");

    await act(async () => bridge.emitPlayhead(BAR + BAR / 2));

    expect(told("Synth: pan")).toBe("C");
    expect(shownBeside("Master: volume")).toBe("−12.0 dB");
  });

  it("says the same as the slider tells a screen reader, and is itself left out of what a screen reader says", async () => {
    await renderApp();

    for (const name of ["Synth: volume", "Master: volume"]) {
      expect(shownBeside(name)).toBe(slider(name).getAttribute("aria-valuetext"));
      expect(readoutOf(name)?.getAttribute("aria-hidden")).toBe("true");
    }
    for (const name of ["Synth: pan", "Snare: pan"]) {
      await act(async () => slider(name).focus());
      expect(shownByKnob(name)).toBe(slider(name).getAttribute("aria-valuetext"));
      expect(captionOf(name)?.getAttribute("aria-hidden")).toBe("true");
    }
  });
});

describe("the readout's room", () => {
  it("is fixed at four characters by default, the widest pan (“L100”), so the slider gives way and the track list never widens", () => {
    expect(declares(".slider-readout", "width", "4ch")).toBe(true);
    expect(declares(".slider-readout", "flex", "none")).toBe(true);
    expect(declares(".slider", "min-width", "0")).toBe(true);
    expect(declares(".labelled-slider", "min-width", "0")).toBe(true);
    expect(declares(".track-list", "flex", "0 1 var\\(--track-list-width, 280px\\)")).toBe(true);
  });

  it("is eight characters for a volume, the widest dB (“−12.0 dB”), in each track head and the Write view's Master row", () => {
    expect(declares(".track-mix", "--mix-readout-width", "8ch")).toBe(true);
    expect(declares(".track-mix .slider-readout", "width", "var\\(--mix-readout-width\\)")).toBe(true);
    expect(declares(".bus-row", "--mix-readout-width", "8ch")).toBe(true);
    expect(declares(".bus-row .slider-readout", "width", "var\\(--mix-readout-width\\)")).toBe(true);
  });

  it("draws digits all one width, so the slider does not shift as the value changes", () => {
    expect(declares(".slider-readout", "font-variant-numeric", "tabular-nums")).toBe(true);
    expect(declares(".slider-readout", "text-align", "right")).toBe(true);
    expect(declares(".slider-readout", "white-space", "nowrap")).toBe(true);
  });

  it("puts the Master row's slider on its own line under the row's name, in the track rows' column, so the readout leaves the slider room to drag", () => {
    expect(declares(".bus-row", "display", "grid")).toBe(true);
    expect(declares(".bus-row", "grid-template-columns", "24px minmax\\(0, 1fr\\)")).toBe(true);
    expect(declares(".bus-row > *", "grid-column", "2")).toBe(true);
    expect(declares(".bus-row .slider-label", "width", "28px")).toBe(true);
  });
});
