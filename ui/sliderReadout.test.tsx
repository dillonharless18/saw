import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { SLIDER_END_INSET } from "./Slider";
import type { CurvePoint, EditCommand, ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { declares } from "./testing/themeRules";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SLIDER_WIDTH = 200;

const mixed: ProjectView = {
  ...project,
  tracks: [track(1, "Synth", { pan: -30, reverbSend: 45 }), track(2, "Snare", { sound: "drums", pan: 30 }), track(3, "Bass", { pan: 0 })],
};

const mixedBy = (command: EditCommand): ProjectView => ({
  ...mixed,
  tracks: mixed.tracks.map((each) => {
    if (command.type === "setTrackPan" && command.trackId === each.id) return { ...each, pan: command.pan };
    if (command.type === "setTrackSend" && command.trackId === each.id) return { ...each, reverbSend: command.send };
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

function laidOut(name: string) {
  const element = slider(name);
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const atPan = (pan: number) => ({ clientX: SLIDER_END_INSET + ((pan + 100) / 200) * (SLIDER_WIDTH - 2 * SLIDER_END_INSET) });

describe("each mix slider shows its value beside it", () => {
  it("shows every track's volume, pan and send", async () => {
    await renderApp();

    expect(shownBeside("Synth: volume")).toBe("100%");
    expect(shownBeside("Synth: pan")).toBe("L30");
    expect(shownBeside("Synth: reverb send")).toBe("45");
    expect(shownBeside("Snare: pan")).toBe("R30");
    expect(shownBeside("Bass: pan")).toBe("C");
    expect(shownBeside("Bass: reverb send")).toBe("0");
  });

  it("shows the Reverb row's size and mix and the Master row's volume", async () => {
    await renderApp();

    expect(shownBeside("Reverb: size")).toBe("50");
    expect(shownBeside("Reverb: mix")).toBe("50");
    expect(shownBeside("Master: volume")).toBe("100%");
  });

  it("follows the pan while it is dragged, before the project catches up", async () => {
    await renderApp();

    await act(async () => {
      fireEvent.mouseDown(laidOut("Bass: pan"), { button: 0, ...atPan(-60) });
    });
    expect(shownBeside("Bass: pan")).toBe("L60");

    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, ...atPan(40) });
    });
    expect(shownBeside("Bass: pan")).toBe("R40");

    await act(async () => {
      fireEvent.mouseUp(window, { button: 0 });
    });
    expect(shownBeside("Bass: pan")).toBe("R40");
  });

  it("follows a key press", async () => {
    await renderApp();

    await act(async () => {
      fireEvent.keyDown(slider("Synth: reverb send"), { key: "ArrowRight" });
    });

    expect(shownBeside("Synth: reverb send")).toBe("46");
  });

  it("follows a curve that sets the value, as the playhead moves", async () => {
    const BAR = project.ticksPerBar;
    const ramp = (from: number, to: number): CurvePoint[] => [
      { tick: BAR, value: from },
      { tick: 2 * BAR, value: to },
    ];
    const bridge = createFakeBridge({
      ...mixed,
      tracks: [track(1, "Synth", { panCurve: ramp(-100, 100), reverbSendCurve: ramp(100, 0) })],
      masterVolumeCurve: ramp(20, 80),
    });
    await renderLoaded(<App bridge={bridge} />);

    expect(shownBeside("Synth: pan")).toBe("L100");
    expect(shownBeside("Synth: reverb send")).toBe("100");
    expect(shownBeside("Master: volume")).toBe("20%");

    await act(async () => bridge.emitPlayhead(BAR + BAR / 2));

    expect(shownBeside("Synth: pan")).toBe("C");
    expect(shownBeside("Synth: reverb send")).toBe("50");
    expect(shownBeside("Master: volume")).toBe("50%");
  });

  it("says the same as the slider tells a screen reader, and is itself left out of what a screen reader says", async () => {
    await renderApp();

    for (const name of ["Synth: volume", "Synth: pan", "Synth: reverb send", "Reverb: size", "Master: volume"]) {
      expect(shownBeside(name)).toBe(slider(name).getAttribute("aria-valuetext"));
      expect(readoutOf(name)?.getAttribute("aria-hidden")).toBe("true");
    }
  });
});

describe("the readout's room", () => {
  it("is fixed at four characters, the widest value (“100%”, “L100”), so the slider gives way and the track list never widens", () => {
    expect(declares(".slider-readout", "width", "4ch")).toBe(true);
    expect(declares(".slider-readout", "flex", "none")).toBe(true);
    expect(declares(".slider", "min-width", "0")).toBe(true);
    expect(declares(".labelled-slider", "min-width", "0")).toBe(true);
    expect(declares(".track-list", "width", "224px")).toBe(true);
    expect(declares(".track-list", "flex", "none")).toBe(true);
  });

  it("draws digits all one width, so the slider does not shift as the value changes", () => {
    expect(declares(".slider-readout", "font-variant-numeric", "tabular-nums")).toBe(true);
    expect(declares(".slider-readout", "text-align", "right")).toBe(true);
    expect(declares(".slider-readout", "white-space", "nowrap")).toBe(true);
  });

  it("puts each of the Reverb row's sliders on its own line beside the row's name, so the readouts leave each slider room to drag", () => {
    expect(declares(".bus-row", "display", "grid")).toBe(true);
    expect(declares(".bus-row", "grid-template-columns", "auto 1fr")).toBe(true);
    expect(declares(".bus-row .labelled-slider", "grid-column", "2")).toBe(true);
    expect(declares(".bus-row .slider-label", "width", "28px")).toBe(true);
  });
});
