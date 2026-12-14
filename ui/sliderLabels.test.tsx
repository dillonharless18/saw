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
  tracks: [track(1, "Synth", { pan: -30, reverbSend: 40 }), track(2, "Snare", { sound: "drums" })],
};

const renderApp = () => renderLoaded(<App bridge={createFakeBridge(withTwoTracks)} />);

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const slider = (name: string) => within(trackList()).getByRole("slider", { name });
const labelShownBeside = (name: string) =>
  slider(name).closest(".labelled-slider")?.querySelector(".slider-label")?.textContent ?? null;
const labelBesideKnob = (name: string) => slider(name).closest(".labelled-knob")?.querySelector(".knob-label")?.textContent ?? null;

describe("each slider shows a short label beside it", () => {
  it.each(["Synth", "Snare"])("%s's row shows Vol beside its slider, and Pan and Send beside their knobs", async (name) => {
    await renderApp();

    expect(labelShownBeside(`${name}: volume`)).toBe("Vol");
    expect(labelBesideKnob(`${name}: pan`)).toBe("Pan");
    expect(labelBesideKnob(`${name}: reverb send`)).toBe("Send");
  });

  it("keeps the track sliders' accessible names, and says on the knobs' hover text that they turn by dragging up or down", async () => {
    await renderApp();

    expect(slider("Synth: volume").getAttribute("title")).toBe(
      "Synth’s volume: all the way up is as written. Option-click to put it back there.",
    );
    expect(slider("Synth: pan").getAttribute("title")).toBe("Synth’s pan: L30. Drag up or down, or Option-click to centre it.");
    expect(slider("Synth: reverb send").getAttribute("title")).toBe(
      "Synth’s reverb send: 40. Drag up or down, or Option-click to send nothing.",
    );
  });

  it("leaves the labels out of what a screen reader says, since each slider's name already says it", async () => {
    await renderApp();

    const labels = within(trackList()).getAllByText(/^(Vol|Pan|Send|Size|Mix)$/);
    expect(labels.length).toBeGreaterThan(0);
    for (const label of labels) expect(label.getAttribute("aria-hidden")).toBe("true");
  });

  it("labels the Master row's slider Vol and the Reverb row's sliders Size and Mix", async () => {
    await renderApp();

    expect(labelShownBeside("Master: volume")).toBe("Vol");
    expect(labelShownBeside("Reverb: size")).toBe("Size");
    expect(labelShownBeside("Reverb: mix")).toBe("Mix");
    expect(slider("Master: volume").getAttribute("title")).toBe(
      "The master volume turns everything you hear down: all the way up is as written. Option-click to put it back there.",
    );
    expect(slider("Reverb: size").getAttribute("title")).toBe(
      "The reverb's size: 50, from a small room at 0 to a large hall at 100. Option-click to put it back at 50.",
    );
    expect(slider("Reverb: mix").getAttribute("title")).toBe(
      "The reverb's mix: 50, how loud the reverb is heard, from none at 0 to 100. Option-click to put it back at 50.",
    );
  });
});
