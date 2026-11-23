// Seam: the project's key and scale, chosen in the header, through the UI.
//
// The bridge is faked at the IPC boundary: `respond` plays the Rust core,
// which owns the table of scales and works out which notes a key holds. The
// fake offers three of the scales, which is enough to choose between.

import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { KeyView, ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

/** A minor, as the core would describe it. */
const aMinor: KeyView = { root: 9, scale: "minor", pitchClasses: [0, 2, 4, 5, 7, 9, 11] };

async function renderApp(open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  render(<App bridge={bridge} />);
  await screen.findByLabelText("Piano roll");
  await act(async () => {});
  return { bridge, user: userEvent.setup() };
}

const keyMenu = () => screen.getByLabelText("Key") as HTMLSelectElement;
const scaleMenu = () => screen.queryByLabelText("Scale") as HTMLSelectElement | null;
const options = (menu: HTMLSelectElement) => [...menu.options].map((option) => option.textContent);

describe("a project with no key", () => {
  it("shows None, offers the twelve notes, and has no Scale menu", async () => {
    await renderApp();

    expect(keyMenu().selectedOptions[0].textContent).toBe("None");
    expect(options(keyMenu())).toEqual(["None", "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]);
    expect(scaleMenu()).toBeNull();
  });

  it("goes into the major key of a note that is chosen", async () => {
    const { bridge, user } = await renderApp();

    await user.selectOptions(keyMenu(), "D");

    expect(bridge.commands).toEqual([{ type: "setKey", key: { root: 2, scale: "major" } }]);
  });
});

describe("the scales on offer", () => {
  it("come from the core: a first key is in whichever scale it lists first", async () => {
    const { bridge, user } = await renderApp();
    bridge.scales = async () => [{ id: "lydian", name: "Lydian" }];
    cleanup();
    render(<App bridge={bridge} />);
    await screen.findByLabelText("Piano roll");
    await act(async () => {});

    await user.selectOptions(keyMenu(), "D");

    expect(bridge.commands).toEqual([{ type: "setKey", key: { root: 2, scale: "lydian" } }]);
  });

  it("says so if they cannot be listed, and a key cannot then be chosen", async () => {
    const bridge = createFakeBridge(project);
    bridge.scales = async () => {
      throw "the core did not answer";
    };
    render(<App bridge={bridge} />);
    await screen.findByLabelText("Piano roll");
    await act(async () => {});

    expect(screen.getByRole("alert").textContent).toMatch(/scales.*the core did not answer/);
    expect(keyMenu().disabled).toBe(true);
  });
});

describe("a project in a key", () => {
  const inAMinor = { ...project, key: aMinor };

  it("shows its root and its scale, and offers every scale the core has by name", async () => {
    await renderApp(inAMinor);

    expect(keyMenu().selectedOptions[0].textContent).toBe("A");
    expect(scaleMenu()?.selectedOptions[0].textContent).toBe("Minor");
    expect(options(scaleMenu()!)).toEqual(["Major", "Minor", "Dorian"]);
  });

  it("keeps the scale when another root is chosen", async () => {
    const { bridge, user } = await renderApp(inAMinor);

    await user.selectOptions(keyMenu(), "E");

    expect(bridge.commands).toEqual([{ type: "setKey", key: { root: 4, scale: "minor" } }]);
  });

  it("keeps the root when another scale is chosen", async () => {
    const { bridge, user } = await renderApp(inAMinor);

    await user.selectOptions(scaleMenu()!, "Dorian");

    expect(bridge.commands).toEqual([{ type: "setKey", key: { root: 9, scale: "dorian" } }]);
  });

  it("gives the keyboard back after a choice, so the app's letter keys are not typed into the menu", async () => {
    const { bridge, user } = await renderApp(inAMinor);

    await user.selectOptions(keyMenu(), "E");
    expect(document.activeElement).not.toBe(keyMenu());
    await user.selectOptions(scaleMenu()!, "Dorian");
    expect(document.activeElement).not.toBe(scaleMenu());

    // F fits the view; it must not be read as the key of F.
    await user.keyboard("f");
    expect(bridge.commands).toHaveLength(2);
  });

  it("drops the key when None is chosen", async () => {
    const { bridge, user } = await renderApp(inAMinor);

    await user.selectOptions(keyMenu(), "None");

    expect(bridge.commands).toEqual([{ type: "setKey", key: null }]);
  });

  it("shows what the core returns, and follows an undo", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => ({ project: { ...inAMinor, doneSteps: [1] }, notes: [] });
    await user.selectOptions(keyMenu(), "A");
    expect(scaleMenu()?.selectedOptions[0].textContent).toBe("Minor");

    // The core undoes the step: no key again.
    bridge.respondHistory = () => ({ project: { ...project, redoStep: 1 }, notes: [] });
    await user.keyboard("{Meta>}z{/Meta}");

    expect(bridge.undoCalls).toBe(1);
    expect(keyMenu().selectedOptions[0].textContent).toBe("None");
    expect(scaleMenu()).toBeNull();
  });
});
