import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { CHECK_KEY, CHECK_REPLY, NO_KEYCHAIN, NO_PANELS, checkBridge, createCheckProvider, requestsBridge } from "./checkCopy";

afterEach(cleanup);

function keychainThatMustNotBeAsked() {
  const bridge = createFakeBridge(project);
  bridge.getApiKey = vi.fn(() => Promise.reject(new Error("the keychain was asked")));
  bridge.setApiKey = vi.fn(() => Promise.reject(new Error("the keychain was written")));
  return bridge;
}

describe("SAW Check's page", () => {
  it("never asks the keychain for the key, nor saves one there", async () => {
    const bridge = keychainThatMustNotBeAsked();
    const checked = checkBridge(bridge).bridge;

    await expect(checked.getApiKey()).resolves.toBe(CHECK_KEY);
    await expect(checked.setApiKey("sk-ant-anything")).rejects.toThrow(NO_KEYCHAIN);
    expect(bridge.getApiKey).not.toHaveBeenCalled();
    expect(bridge.setApiKey).not.toHaveBeenCalled();
  });

  it("opens straight to the chat, and Claude's reply there is scripted, with a table", async () => {
    const bridge = keychainThatMustNotBeAsked();
    await renderLoaded(<App bridge={checkBridge(bridge).bridge} createProvider={createCheckProvider} />);

    const box = await screen.findByLabelText("Ask Claude");
    fireEvent.input(box, { target: { value: "Anything?" } });
    fireEvent.keyDown(box, { key: "Enter" });

    expect(await screen.findByText(CHECK_REPLY)).toBeTruthy();
    expect(await screen.findByRole("table")).toBeTruthy();
    expect(document.querySelectorAll(".chat-messages table")).toHaveLength(1);
    expect(bridge.getApiKey).not.toHaveBeenCalled();
  });

  it("shows a project a check step got from the core, as the page's own plugin edits are shown", async () => {
    const bridge = keychainThatMustNotBeAsked();
    const { bridge: checked, show } = checkBridge(bridge);
    const seen: number[] = [];
    const unsubscribe = checked.onPluginEdited((shown) => seen.push(shown.edition));

    show({ ...project, edition: 7 });
    unsubscribe();
    show({ ...project, edition: 8 });

    expect(seen).toEqual([7]);
  });
});

describe("SAW Check's page running the 20 requests", () => {
  const opened = { project, name: "requests-start", notice: null };

  it("gives Claude the key the runner handed it, never the keychain's, and saves none", async () => {
    const bridge = keychainThatMustNotBeAsked();
    const checked = requestsBridge(bridge, { key: "sk-ant-handed-over", openStart: async () => opened }).bridge;

    await expect(checked.getApiKey()).resolves.toBe("sk-ant-handed-over");
    await expect(checked.setApiKey("sk-ant-anything")).rejects.toThrow(NO_KEYCHAIN);
    expect(bridge.getApiKey).not.toHaveBeenCalled();
  });

  it("with no key handed over, the scripted Claude's stand-in key is used", async () => {
    const checked = requestsBridge(keychainThatMustNotBeAsked(), { key: null, openStart: async () => null }).bridge;

    await expect(checked.getApiKey()).resolves.toBe(CHECK_KEY);
  });

  it("opens the start song where SAW reopens the last song at launch, and says when it is open", async () => {
    const { bridge, opened: isOpen } = requestsBridge(keychainThatMustNotBeAsked(), { key: null, openStart: async () => opened });

    await expect(bridge.reopenLastProject()).resolves.toBe(opened);
    await expect(isOpen).resolves.toBeUndefined();
  });

  it("refuses every tool that would open a macOS panel, so a run never waits on one", async () => {
    const { bridge } = requestsBridge(keychainThatMustNotBeAsked(), { key: null, openStart: async () => null });

    for (const opensAPanel of [bridge.saveProject(true), bridge.openProject(true), bridge.exportSongWav(), bridge.exportTrackNamed("Lead"), bridge.pickAudio()]) {
      await expect(opensAPanel).rejects.toThrow(NO_PANELS);
    }
  });
});
