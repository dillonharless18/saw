import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView, SendView } from "./bridge";
import { SLIDER_END_INSET } from "./Slider";
import { bus, createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoadedInMix } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const VERB = 7;
const DELAY = 8;
const DRUMS = 9;
const SLIDER_WIDTH = 200;
const SYNTH = { strip: "track", track: 1 } as const;

const sent = (busId: number, amount: number, curve: SendView["curve"] = []): SendView => ({ busId, amount, curve });

const mixing = (sends: SendView[], busesItMaySendTo: number[]): ProjectView => ({
  ...project,
  arrangement: "mix",
  buses: [
    bus(VERB, "Verb"),
    bus(DELAY, "Delay"),
    bus(DRUMS, "Drums"),
  ],
  tracks: [track(1, "Synth", { reverbSend: 10, sends, busesItMaySendTo })],
});

async function renderApp(start: ProjectView) {
  const bridge = createFakeBridge(start);
  await renderLoadedInMix(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const synth = () => within(screen.getByRole("group", { name: "Synth strip" }));
const sendSlider = (bus: string) => synth().getByRole("slider", { name: `Synth: send to ${bus}` });
const addMenu = () => synth().getByRole("combobox", { name: "Synth: add a send" }) as HTMLSelectElement;
const offered = () => within(addMenu()).getAllByRole("option").filter((option) => !(option as HTMLOptionElement).disabled).map((option) => option.textContent);
const shownSends = () => synth().queryAllByRole("slider", { name: /^Synth: send to / }).map((slider) => [slider.getAttribute("aria-label"), Number(slider.getAttribute("aria-valuenow"))]);

function laidOut(bus: string) {
  const element = sendSlider(bus);
  element.getBoundingClientRect = () => ({ left: 0, width: SLIDER_WIDTH, top: 0, height: 16 }) as DOMRect;
  return element;
}
const at = (percent: number) => ({ clientX: SLIDER_END_INSET + (percent / 100) * (SLIDER_WIDTH - 2 * SLIDER_END_INSET) });

async function drag(bus: string, first: number, ...rest: number[]) {
  await act(async () => {
    fireEvent.mouseDown(laidOut(bus), { button: 0, ...at(first) });
  });
  for (const percent of rest) {
    await act(async () => {
      fireEvent.mouseMove(window, { buttons: 1, ...at(percent) });
    });
  }
  await act(async () => {
    fireEvent.mouseUp(window, { button: 0 });
  });
}

describe("a track strip's Sends section", () => {
  it("lists each send in its order after the reverb send, named by its bus and showing its amount, with Add send last", async () => {
    await renderApp(mixing([sent(DELAY, 30), sent(VERB, 15)], [DRUMS]));

    expect(shownSends()).toEqual([
      ["Synth: send to Delay", 30],
      ["Synth: send to Verb", 15],
    ]);
    const topToBottom = [synth().getByRole("slider", { name: "Synth: reverb send" }), sendSlider("Delay"), sendSlider("Verb"), addMenu(), synth().getByRole("slider", { name: "Synth: pan" })];
    topToBottom.slice(1).forEach((below, at) => {
      expect(topToBottom[at].compareDocumentPosition(below) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });
    expect(synth().getByText("Delay", { selector: ".slider-label" })).toBeTruthy();
  });

  it("shows a send that follows its curve at the curve's value, and says the curve sets it", async () => {
    await renderApp(mixing([sent(VERB, 15, [{ tick: 0, value: 60 }])], []));

    expect(Number(sendSlider("Verb").getAttribute("aria-valuenow"))).toBe(60);
    expect(sendSlider("Verb").getAttribute("title")).toContain("Synth’s send to Verb follows its curve");
  });

  it("changes a send's amount with the arrow keys, one edit a press", async () => {
    const { bridge } = await renderApp(mixing([sent(VERB, 15)], []));

    await act(async () => {
      fireEvent.keyDown(sendSlider("Verb"), { key: "ArrowRight" });
    });

    expect(bridge.commands).toEqual([{ type: "setSend", of: SYNTH, busId: VERB, amount: 16 }]);
    expect(Number(sendSlider("Verb").getAttribute("aria-valuenow"))).toBe(16);
  });

  it("sends a drag's values live and then one end, so the core keeps the drag as one undo step", async () => {
    const { bridge } = await renderApp(mixing([sent(VERB, 15)], []));

    await drag("Verb", 40, 55, 70);

    expect(bridge.dragCalls).toEqual([40, 55, 70].map((amount) => ({ type: "send", of: SYNTH, busId: VERB, amount })));
    expect(bridge.endDragCalls).toBe(1);
    expect(bridge.commands).toEqual([]);
  });

  it("takes a send off with its × button, as one edit, and shows the sends the core sends back", async () => {
    const { bridge, user } = await renderApp(mixing([sent(DELAY, 30), sent(VERB, 15)], [DRUMS]));

    await user.click(synth().getByRole("button", { name: "Synth: take off the send to Delay" }));

    expect(bridge.commands).toEqual([{ type: "removeSend", of: SYNTH, busId: DELAY }]);
    expect(shownSends()).toEqual([["Synth: send to Verb", 15]]);
  });
});

describe("a track strip's Add send menu", () => {
  it("offers only the buses the track may send to, in the buses' order", async () => {
    await renderApp(mixing([sent(DELAY, 30)], [DRUMS, VERB]));

    expect(offered()).toEqual(["Verb", "Drums"]);
    expect(addMenu().value).toBe("");
  });

  it("adds a send to the chosen bus last among the sends, as one edit, and shows the sends and buses the core sends back", async () => {
    const { bridge, user } = await renderApp(mixing([sent(DELAY, 30)], [VERB, DRUMS]));

    await user.selectOptions(addMenu(), "Drums");

    expect(bridge.commands).toEqual([{ type: "addSend", of: SYNTH, place: 1, busId: DRUMS }]);
    expect(shownSends()).toEqual([
      ["Synth: send to Delay", 30],
      ["Synth: send to Drums", 0],
    ]);
    expect(offered()).toEqual(["Verb"]);
  });

  it("is greyed out and says why when there is no bus left to send to", async () => {
    await renderApp(mixing([sent(VERB, 15)], []));

    expect(addMenu().disabled).toBe(true);
    expect(addMenu().getAttribute("title")).toBe("Synth already sends to every bus it may. A bus never sends back to one that feeds it.");
  });

  it("is greyed out and says so when the project has no bus", async () => {
    await renderApp({ ...mixing([], []), buses: [] });

    expect(addMenu().disabled).toBe(true);
    expect(addMenu().getAttribute("title")).toBe("There is no bus yet to send Synth to.");
  });
});
