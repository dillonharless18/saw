import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { pressKey, project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const countInSwitch = () => screen.getByRole("button", { name: "Count-in" });
const pressed = () => countInSwitch().getAttribute("aria-pressed");
const recordButton = () => screen.getByRole("button", { name: "Record" });

async function renderApp(start: ProjectView = project) {
  const bridge = createFakeBridge(start);
  bridge.keyboardsOpened = ["Keys"];
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

describe("the count-in switch", () => {
  it("is on in a project that has not turned it off", async () => {
    await renderApp();

    expect(pressed()).toBe("true");
    expect(countInSwitch().title).toBe("Count-in on: R from stopped clicks one bar before recording");
  });

  it("shows a project saved with the count-in off as off", async () => {
    await renderApp({ ...project, countInOn: false });

    expect(pressed()).toBe("false");
    expect(countInSwitch().title).toBe("Count-in off: R from stopped records at once");
  });

  it("sends one change on each click, off then on again, and it is not an edit", async () => {
    const { bridge, user } = await renderApp();

    await user.click(countInSwitch());
    expect(bridge.countInCalls).toEqual([false]);
    await waitFor(() => expect(pressed()).toBe("false"));

    await user.click(countInSwitch());
    expect(bridge.countInCalls).toEqual([false, true]);
    await waitFor(() => expect(pressed()).toBe("true"));
    expect(bridge.commands).toEqual([]);
  });

  it("has no key: C and K, the keys beside it, do not switch it", async () => {
    const { bridge } = await renderApp();

    await pressKey("c");
    await pressKey("k");

    expect(bridge.countInCalls).toEqual([]);
    expect(pressed()).toBe("true");
  });

  it("says so when the switch is refused, and the button stays as it was", async () => {
    const { bridge, user } = await renderApp();
    bridge.setCountIn = async () => {
      throw new Error("the session is busy");
    };

    await user.click(countInSwitch());

    expect((await screen.findByRole("alert")).textContent).toBe("Could not switch the count-in: the session is busy");
    expect(pressed()).toBe("true");
  });
});

describe("R with the count-in switch", () => {
  it("off: R asks to record with no count-in, and recording starts at once", async () => {
    const { bridge, user } = await renderApp({ ...project, countInOn: false });

    await user.keyboard("r");

    expect(bridge.recordCountIns).toEqual([false]);
    expect(screen.getByText("Recording")).toBeTruthy();
    expect(screen.queryByText(/Count-in \d/)).toBeNull();
  });

  it("off by a click: the Record button asks with no count-in, and says it records at once", async () => {
    const { bridge, user } = await renderApp();
    await user.click(countInSwitch());

    await waitFor(() => expect(recordButton().title).toBe("Record what you play onto the track showing, at once (R)"));
    await user.click(recordButton());

    expect(bridge.recordCountIns).toEqual([false]);
  });

  it("on: R asks to record with a count-in", async () => {
    const { bridge, user } = await renderApp();

    expect(recordButton().title).toBe("Record what you play onto the track showing, after a bar's count-in when stopped (R)");
    await user.keyboard("r");

    expect(bridge.recordCountIns).toEqual([true]);
  });
});
