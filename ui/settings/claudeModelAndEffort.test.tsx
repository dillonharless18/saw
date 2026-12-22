import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

async function openClaudePane(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge();
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  const user = userEvent.setup();
  await user.click(within(window).getByRole("tab", { name: "Claude" }));
  return { bridge, window, user };
}

const radio = (window: HTMLElement, name: string) => within(window).findByRole<HTMLInputElement>("radio", { name });

const optionsOf = (group: HTMLElement) => within(group).getAllByRole("radio").map((each) => each.closest("label")?.textContent);

const lineOf = (input: HTMLElement) => document.getElementById(input.getAttribute("aria-describedby") ?? "")?.textContent;

describe("Claude: the model and effort", () => {
  it("offers Opus 5.6, Opus 5.5, Sonnet 5.6, Sonnet 5.5 and Haiku 5.5, newest first in each family, and low, medium and high effort, with Opus 5.6 at medium picked when none is kept", async () => {
    const { window } = await openClaudePane();

    const models = await within(window).findByRole("group", { name: "Model" });
    const effort = within(window).getByRole("group", { name: "Effort" });
    expect(optionsOf(models)).toEqual(["Opus 5.6", "Opus 5.5", "Sonnet 5.6", "Sonnet 5.5", "Haiku 5.5"]);
    expect(optionsOf(effort)).toEqual(["Low", "Medium", "High"]);
    expect((await radio(window, "Opus 5.6")).checked).toBe(true);
    expect((await radio(window, "Medium")).checked).toBe(true);
  });

  it("says what each choice trades, price against quality and thinking", async () => {
    const { window } = await openClaudePane();

    expect(lineOf(await radio(window, "Opus 5.6"))).toContain("Anthropic suggests starting with");
    expect(lineOf(await radio(window, "Opus 5.6"))).toContain("the most");
    expect(lineOf(await radio(window, "Opus 5.5"))).toContain("the most");
    expect(lineOf(await radio(window, "Sonnet 5.6"))).toContain("half an Opus's price");
    expect(lineOf(await radio(window, "Sonnet 5.5"))).toContain("half an Opus's price");
    expect(lineOf(await radio(window, "Haiku 5.5"))).toContain("a fortieth to a twentieth of an Opus's price");
    expect(lineOf(await radio(window, "Low"))).toContain("Thinks least");
    expect(lineOf(await radio(window, "Medium"))).toContain("As SAW has always asked");
    expect(lineOf(await radio(window, "High"))).toContain("Thinks longest");
  });

  it("says a change is heard from Claude's next answer, which pays to write the cache again", async () => {
    const { window } = await openClaudePane();

    const models = await within(window).findByRole("group", { name: "Model" });
    const hint = document.getElementById(models.getAttribute("aria-describedby") ?? "")?.textContent;
    expect(hint).toContain("from Claude's next answer");
    expect(hint).toContain("pays to write Claude's cache again");
  });

  it("shows the model and effort kept", async () => {
    const { window } = await openClaudePane((bridge) => {
      bridge.keptBrain = { provider: "anthropic", model: "claude-haiku-5-5", effort: "high" };
    });

    expect((await radio(window, "Haiku 5.5")).checked).toBe(true);
    expect((await radio(window, "High")).checked).toBe(true);
  });

  it("shows Opus 5.5 kept from before Opus 5.6, unchanged", async () => {
    const { window } = await openClaudePane((bridge) => {
      bridge.keptBrain = { provider: "anthropic", model: "claude-opus-5-5", effort: "medium" };
    });

    expect((await radio(window, "Opus 5.5")).checked).toBe(true);
    expect((await radio(window, "Opus 5.6")).checked).toBe(false);
  });

  it("keeps a model and an effort picked, each leaving the other as it was", async () => {
    const { bridge, window, user } = await openClaudePane();

    await user.click(await radio(window, "Sonnet 5.6"));
    await waitFor(() => expect(bridge.keptBrain).toEqual({ provider: "anthropic", model: "claude-sonnet-5-6", effort: "medium" }));
    await user.click(await radio(window, "Low"));

    await waitFor(() => expect(bridge.keptBrain).toEqual({ provider: "anthropic", model: "claude-sonnet-5-6", effort: "low" }));
    const low = await radio(window, "Low");
    await waitFor(() => expect(low.checked).toBe(true));
    expect((await radio(window, "Sonnet 5.6")).checked).toBe(true);
  });

  it("says why a pick could not be kept and keeps the one before", async () => {
    const { window, user } = await openClaudePane((bridge) => {
      bridge.brainRefusal = "SAW could not keep this setting for the next launch: disk full";
    });

    await user.click(await radio(window, "Haiku 5.5"));

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect((await radio(window, "Opus 5.6")).checked).toBe(true);
  });
});
