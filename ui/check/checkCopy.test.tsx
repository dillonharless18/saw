import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { CHECK_KEY, CHECK_REPLY, NO_KEYCHAIN, checkBridge, createCheckProvider } from "./checkCopy";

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
