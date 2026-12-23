import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolResult } from "../model/provider";
import { EXPORT_CANCELLED } from "../model/tools";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";
import { chooseFromTrackMenu } from "../testing/trackMenu";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const EXPORT = { id: "export1", name: "export_track", input: { track: "Vocal Guide" } };
const SENT = "Exported “Vocal Guide.mid” for Synthesizer V. Next, in Synthesizer V's window, …";

async function askedToExport(bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(asks(EXPORT), says("It's ready for Synthesizer V."));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await user.click(screen.getByLabelText("Ask Claude"));
  await user.keyboard("send the Vocal Guide to Synthesizer V{Enter}");
  await screen.findByText("It's ready for Synthesizer V.");
  return { provider, bridge, user };
}

function resultSentBack(provider: ReturnType<typeof createScriptedProvider>): ToolResult {
  const sent = provider.requests[1].messages.at(-1);
  if (sent?.role !== "toolResults") throw new Error("no tool results were sent back");
  return sent.results[0];
}

describe("Claude exports a track alone", () => {
  it("exports the track it names, tells Claude the singer's next steps, and shows a card naming the file", async () => {
    const bridge = createFakeBridge(project);
    bridge.trackExported = { words: SENT, fileName: "Vocal Guide.mid", inFinder: "/Songs/Vocal Guide.mid" };
    const { provider, user } = await askedToExport(bridge);

    expect(bridge.tracksExported).toEqual(["Vocal Guide"]);
    expect(resultSentBack(provider)).toMatchObject({ isError: false, content: SENT });
    const card = screen.getByRole("group", { name: "Exported Vocal Guide.mid" });
    expect(screen.getAllByRole("button", { name: "Show in Finder" })).toEqual([within(card).getByRole("button", { name: "Show in Finder" })]);
    expect(card.textContent).toContain("“Vocal Guide.mid”");
    await user.click(within(card).getByRole("button", { name: "Show in Finder" }));
    expect(bridge.shownInFinder).toEqual(["/Songs/Vocal Guide.mid"]);
  });

  it("tells Claude when the user closed the save panel, and shows no card", async () => {
    const bridge = createFakeBridge(project);
    bridge.trackExported = null;
    const { provider } = await askedToExport(bridge);

    expect(resultSentBack(provider)).toMatchObject({ isError: false, content: EXPORT_CANCELLED });
    expect(screen.queryByRole("group", { name: /^Exported/ })).toBeNull();
    expect(screen.getByText("Asked where to save Vocal Guide as MIDI")).toBeTruthy();
  });

  it("passes SAW's refusal back to Claude, such as a track that is not in the song", async () => {
    const bridge = createFakeBridge(project);
    bridge.refuseTrackExport = 'There is no track named "Vocal Guide". The tracks are: "Synth".';
    const { provider } = await askedToExport(bridge);

    expect(resultSentBack(provider)).toMatchObject({ isError: true, content: 'There is no track named "Vocal Guide". The tracks are: "Synth".' });
  });

  it("words the step in the list as asking where to save the track, as the save panel may be closed", async () => {
    await askedToExport();

    expect(screen.getByText("Asked where to save Vocal Guide as MIDI")).toBeTruthy();
    expect(screen.queryByText("Exported Vocal Guide as MIDI")).toBeNull();
  });
});

describe("the user exports a track alone from its menu", () => {
  it("exports that track, then shows the finished words with Show in Finder", async () => {
    const bridge = createFakeBridge(project);
    bridge.trackExported = { words: SENT, fileName: "Synth.mid", inFinder: "/Songs/Synth.mid" };
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    chooseFromTrackMenu("Synth", "Export Track as MIDI…");

    expect(await screen.findByText(SENT)).toBeTruthy();
    expect(bridge.tracksExported).toEqual([1]);
    await userEvent.setup().click(screen.getByRole("button", { name: "Show in Finder" }));
    expect(bridge.shownInFinder).toEqual(["/Songs/Synth.mid"]);
  });
});
