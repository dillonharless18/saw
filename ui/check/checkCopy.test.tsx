import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { CHECK_KEY, CHECK_REPLY, LAUNCH_PICTURE, NO_KEYCHAIN, checkBridge, createCheckProvider, launchRun, type CheckShell } from "./checkCopy";

afterEach(cleanup);

function keychainThatMustNotBeAsked() {
  const bridge = createFakeBridge(project);
  bridge.getApiKey = vi.fn(() => Promise.reject(new Error("the keychain was asked")));
  bridge.setApiKey = vi.fn(() => Promise.reject(new Error("the keychain was written")));
  return bridge;
}

function shell(drawn: boolean[], picture: () => Promise<void> = async () => {}) {
  const done: string[] = [];
  const calls: CheckShell = {
    isDrawn: () => drawn.shift() ?? false,
    keepPicture: async (name) => {
      done.push(`picture ${name}`);
      await picture();
    },
    done: async () => {
      done.push("done");
    },
    wait: async () => {},
  };
  return { calls, done };
}

describe("SAW Check's page", () => {
  it("never asks the keychain for the key, nor saves one there", async () => {
    const bridge = keychainThatMustNotBeAsked();
    const checked = checkBridge(bridge);

    await expect(checked.getApiKey()).resolves.toBe(CHECK_KEY);
    await expect(checked.setApiKey("sk-ant-anything")).rejects.toThrow(NO_KEYCHAIN);
    expect(bridge.getApiKey).not.toHaveBeenCalled();
    expect(bridge.setApiKey).not.toHaveBeenCalled();
  });

  it("opens straight to the chat, and Claude's reply there is scripted", async () => {
    const bridge = keychainThatMustNotBeAsked();
    await renderLoaded(<App bridge={checkBridge(bridge)} createProvider={createCheckProvider} />);

    const box = await screen.findByLabelText("Ask Claude");
    fireEvent.input(box, { target: { value: "Anything?" } });
    fireEvent.keyDown(box, { key: "Enter" });

    expect(await screen.findByText(CHECK_REPLY)).toBeTruthy();
    expect(bridge.getApiKey).not.toHaveBeenCalled();
  });
});

describe("the launch run", () => {
  it("pictures the window once the page is drawn, then quits", async () => {
    const { calls, done } = shell([false, false, true]);

    const run = await launchRun(calls);

    expect(done).toEqual([`picture ${LAUNCH_PICTURE}`, "done"]);
    expect(run).toEqual({ drawn: true, pictured: LAUNCH_PICTURE, failure: null });
  });

  it("still quits when the page is never drawn", async () => {
    const { calls, done } = shell([]);

    const run = await launchRun(calls);

    expect(done).toEqual(["done"]);
    expect(run.drawn).toBe(false);
  });

  it("still quits when the picture fails, and says why", async () => {
    const { calls, done } = shell([true], () => Promise.reject(new Error("SAW's window could not be pictured.")));

    const run = await launchRun(calls);

    expect(done).toEqual([`picture ${LAUNCH_PICTURE}`, "done"]);
    expect(run.failure).toContain("could not be pictured");
  });
});
