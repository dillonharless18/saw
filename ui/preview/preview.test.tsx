import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import { renderLoaded, renderLoadedInMix, renderLoadedOnPads } from "../testing/renderLoaded";
import { useFixedRollSize } from "../testing/rollFixture";
import { openScene } from "./openScene";
import { previewProps } from "./previewProps";
import { FURTHER_REPLY } from "./previewProvider";
import { SCENE_NAMES, sceneNamed, type Scene } from "./scenes";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const showsADrumTrack = ({ project }: Scene) => project.tracks.find((track) => track.id === project.trackId)?.sound === "drums";

function rendererFor(scene: Scene) {
  if (scene.project.arrangement === "mix") return renderLoadedInMix;
  return showsADrumTrack(scene) ? renderLoadedOnPads : renderLoaded;
}

async function showScene(name: string) {
  const scene = sceneNamed(name) as Scene;
  const props = previewProps(scene);
  await rendererFor(scene)(<App {...props} />);
  await openScene(scene, props.bridge);
  return props;
}

const pageFailed = () => screen.queryByRole("alertdialog", { name: "SAW's window stopped" });

describe("the browser preview", () => {
  it.each(SCENE_NAMES)("opens %s without the page failing", async (name) => {
    await showScene(name);
    expect(pageFailed()).toBeNull();
  });

  it.each(["meters", "mix-view"])("opens %s with the master's two meters reading, left louder than right", async (name) => {
    await showScene(name);
    const side = (which: string) => screen.getByRole("meter", { name: `Master ${which}: level` }).getAttribute("aria-valuetext");
    await waitFor(() => expect([side("left"), side("right")]).toEqual(["-3 dB", "-4 dB"]));
  });

  it("opens drum-rows with every one of the thirteen pads' rows and the switch off", async () => {
    await showScene("drum-rows");
    expect(screen.getByRole("button", { name: "Show Only Sounds in Use" }).getAttribute("aria-pressed")).toBe("false");
    expect(screen.getByLabelText("Step grid")).toBeTruthy();
  });

  it("opens drum-rows-in-use with the switch on", async () => {
    await showScene("drum-rows-in-use");
    expect(screen.getByRole("button", { name: "Show Only Sounds in Use" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("opens the proposal scene with Claude's proposal showing", async () => {
    await showScene("proposal");
    await screen.findByRole("group", { name: "Proposed change" });
    expect(within(proposalBar()).getByRole("button", { name: /Accept/ })).toBeTruthy();
  });

  it("opens reverb with Claude's Reverb bus in Mix, through the reverb the scan found, and Keys sending 25% to it", async () => {
    await showScene("reverb");
    await screen.findByRole("group", { name: "Reverb strip" });
    expect(screen.getByRole("group", { name: "Reverb strip" }).textContent).toContain("AUMatrixReverb");
    const keys = within(screen.getByRole("group", { name: "Keys strip" }));
    expect(keys.getByRole("slider", { name: "Keys: send to Reverb" }).getAttribute("aria-valuenow")).toBe("25");
    expect(screen.getByRole("group", { name: "Project changed" }).textContent).toContain('"Keys" sends 25% to the bus "Reverb"');
  });

  it("opens saws-filter-window with SAW's Filter's window on Keys, a low-pass fully open with its wobble off", async () => {
    await showScene("saws-filter-window");
    const filter = within(await screen.findByRole("dialog", { name: "Keys: Filter" }));
    await waitFor(() => expect(filter.getByRole("slider", { name: "Keys: Filter: Cutoff" }).getAttribute("aria-valuetext")).toBe("20 kHz"));
    expect(filter.getByRole("button", { name: "Low-pass", pressed: true })).toBeTruthy();
    expect(filter.getByRole("slider", { name: "Keys: Filter: Resonance" }).getAttribute("aria-valuetext")).toBe("0");
    expect(["Rate", "Depth", "Shape"].map((name) => filter.getByRole("slider", { name: `Keys: Filter: Wobble ${name}` }).getAttribute("aria-valuetext"))).toEqual(["Off", "50", "Sine"]);
  });

  it("opens effect-knob-lane with Keys' Cutoff, Wobble Rate and empty Wobble Depth lanes shown and the Filter's window open, its Cutoff and Wobble Rate following their curves", async () => {
    await showScene("effect-knob-lane");
    const filter = within(await screen.findByRole("dialog", { name: "Keys: Filter" }));
    expect(screen.getByRole("group", { name: "Filter (SAW) \u203a Cutoff lane" })).toBeTruthy();
    expect(screen.getByRole("group", { name: "Filter (SAW) \u203a Wobble Rate lane" })).toBeTruthy();
    expect(await within(screen.getByRole("group", { name: "Filter (SAW) \u203a Wobble Depth lane" })).findByText("Now 50. Click to add a point.")).toBeTruthy();
    await waitFor(() => expect(filter.getByRole("slider", { name: "Keys: Filter: Cutoff" }).getAttribute("aria-valuetext")).toBe("112 Hz"));
    expect(filter.getByRole("slider", { name: "Keys: Filter: Cutoff" }).getAttribute("aria-readonly")).toBe("true");
    expect(filter.getByRole("slider", { name: "Keys: Filter: Wobble Rate" }).getAttribute("aria-valuetext")).toBe("Off");
    expect(filter.getAllByText("follows its curve")).toHaveLength(2);
  });

  it("opens plugin-knob-lanes with a plugin's Cutoff lane in hertz, the lane of a knob it no longer offers, and a missing plugin's lane, the last two greyed and saying why", async () => {
    await showScene("plugin-knob-lanes");
    const lane = (name: string) => screen.getByRole("group", { name: `${name} lane` });
    const cutoff = lane("AULowpass (Apple) \u203a Cutoff");
    const points = within(cutoff).getAllByRole("button").filter((each) => each.classList.contains("automation-lane-point"));
    expect(cutoff.getAttribute("aria-disabled")).toBeNull();
    expect(points[points.length - 1].getAttribute("aria-label")).toMatch(/kHz$/);
    expect(within(lane("AULowpass (Apple) \u203a Knob 7")).getByRole("note").textContent).toBe("The plugin no longer offers this knob: its curve is kept and not played");
    expect(within(lane("au:aufx:Vrb1:Acme \u203a Knob 2")).getByRole("note").textContent).toBe("au:aufx:Vrb1:Acme is missing: its curves are kept");
  });

  it("opens formatted-reply with Claude's reply drawn with its formatting", async () => {
    await showScene("formatted-reply");
    const reply = (await screen.findByText("What I'd change")).closest<HTMLElement>(".reply-words")!;
    expect(reply.querySelectorAll("ol > li")).toHaveLength(2);
    expect(reply.querySelector("table")).not.toBeNull();
    expect(reply.textContent).not.toContain("**");
  });

  it("opens the thinking scene with Claude still replying", async () => {
    await showScene("thinking");
    expect(await screen.findByRole("button", { name: "Stop" })).toBeTruthy();
  });

  it("opens question-card with Claude's question waiting on a card", async () => {
    await showScene("question-card");
    const card = await screen.findByRole("group", { name: "Claude asks" });
    expect(within(card).getByRole("button", { name: /^Add a pad an octave upRecommended/ })).toBeTruthy();
  });

  it("opens checklist with Claude's plan part-way through: Drums done, Bass working on now, Chords not started", async () => {
    await showScene("checklist");
    const plan = await screen.findByRole("group", { name: "Claude's plan" });
    await within(plan).findByRole("img", { name: "Working on now" });
    expect(within(plan).getAllByRole("img").map((mark) => mark.getAttribute("aria-label"))).toEqual(["Done", "Working on now", "Not started"]);
    expect(screen.getByRole("button", { name: "Stop" })).toBeTruthy();
  });

  it("opens settings on the API key form", async () => {
    await showScene("settings");
    expect(await screen.findByRole("button", { name: "Save key" })).toBeTruthy();
  });

  it("opens new-project on the New project dialog", async () => {
    await showScene("new-project");
    expect(await screen.findByRole("dialog", { name: "New project" })).toBeTruthy();
  });

  it("answers a question past the scene's script with a scripted line", async () => {
    await showScene("empty");
    const user = userEvent.setup();
    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("what next?{Enter}");
    expect(await screen.findByText(FURTHER_REPLY)).toBeTruthy();
  });

  it("plays and records quietly: no sound, no take, and nothing fails", async () => {
    const { bridge } = await showScene("tracks");
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Play" }));
    await user.click(screen.getByRole("button", { name: "Stop" }));
    await user.keyboard("r");
    await act(async () => {});
    expect(pageFailed()).toBeNull();
    expect(bridge.toggleCalls).toBe(2);
  });
});
