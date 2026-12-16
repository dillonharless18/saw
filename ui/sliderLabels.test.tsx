import { cleanup, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const withTwoTracks: ProjectView = {
  ...project,
  tracks: [track(1, "Synth", { pan: -30 }), track(2, "Snare", { sound: "drums" })],
};

const renderApp = () => renderLoaded(<App bridge={createFakeBridge(withTwoTracks)} />);

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const slider = (name: string) => within(trackList()).getByRole("slider", { name });
const labelShownBeside = (name: string) =>
  slider(name).closest(".labelled-slider")?.querySelector(".slider-label")?.textContent ?? null;
const labelBesideKnob = (name: string) => slider(name).closest(".labelled-knob")?.querySelector(".knob-label")?.textContent ?? null;

describe("each slider shows a short label beside it", () => {
  it.each(["Synth", "Snare"])("%s's row shows Vol beside its slider, and Pan beside its knob", async (name) => {
    await renderApp();

    expect(labelShownBeside(`${name}: volume`)).toBe("Vol");
    expect(labelBesideKnob(`${name}: pan`)).toBe("Pan");
  });

  it("keeps the track sliders' accessible names, and says on the knobs' hover text that they turn by dragging up or down", async () => {
    await renderApp();

    expect(slider("Synth: volume").getAttribute("title")).toBe(
      "Synth’s volume: all the way up is as written. Option-click to put it back there.",
    );
    expect(slider("Synth: pan").getAttribute("title")).toBe("Synth’s pan: L30. Drag up or down, or Option-click to centre it.");
  });

  it("leaves the labels out of what a screen reader says, since each slider's name already says it", async () => {
    await renderApp();

    const labels = within(trackList()).getAllByText(/^(Vol|Pan)$/);
    expect(labels.length).toBeGreaterThan(0);
    for (const label of labels) expect(label.getAttribute("aria-hidden")).toBe("true");
  });

  it("labels the Master row's slider Vol, with no Reverb row above it", async () => {
    await renderApp();

    expect(labelShownBeside("Master: volume")).toBe("Vol");
    expect(slider("Master: volume").getAttribute("title")).toBe(
      "The master volume turns everything you hear down: all the way up is as written. Option-click to put it back there.",
    );
    expect(within(trackList()).queryByRole("slider", { name: /^Reverb/ })).toBeNull();
  });
});
