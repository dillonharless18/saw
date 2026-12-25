import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ClipView, ProjectView } from "./bridge";
import { claudeHasAnswered } from "./testing/askClaude";
import { blockNamed } from "./testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import type { ToolCall } from "./model/provider";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says } from "./testing/scriptedProvider";
import { zIndexOf } from "./testing/themeRules";
import { DiscardProposalDialog } from "./DiscardProposalDialog";
import { ExportSilentDialog } from "./ExportSilentDialog";
import { SaveFirstDialog } from "./SaveFirstDialog";
import { APPLY_QUESTION, ApplyToTakeDialog } from "./teachSounds/ApplyToTakeDialog";
import { OPENS_TEACH_YOUR_SOUNDS, TEACH_YOUR_SOUNDS } from "./teachSounds/teachSoundsState";
import { UnsavedChangesDialog } from "./UnsavedChangesDialog";
import type { PictureDrawing } from "./chat/readPicture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const RATE = 48_000;
const chorusTake: ClipView = {
  ...clipOverBars(2, "Chorus take", 3, 4, BAR),
  kind: "audio",
  fades: { inFrames: 0, outFrames: 0, rate: RATE, roomFrames: 8 * RATE, crossfadeInFrames: 0, crossfadeOutFrames: 0, soundEndTick: 6 * BAR },
};
const withAnAudioClip: ProjectView = {
  ...emptyProject,
  tempoBpm: 120,
  lengthBars: 8,
  lengthTicks: 8 * BAR,
  tracks: [track(1, "Synth"), track(2, "Vocals", { sound: "audio", clips: [chorusTake] })],
};

const importCall: ToolCall = { id: "i1", name: "change_clip", input: { operation: "import", track: "", bar: 3, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "" } };
const NOTHING_IMPORTED = "Nothing was imported.";
const SHOT = { mediaType: "image/png" as const, data: "UExVR0lO" };
const drawing: PictureDrawing = {
  measure: async () => ({ width: 800, height: 600 }),
  redraw: async () => "REDRAWN",
  base64Of: async () => SHOT.data,
};

const saveFirst = () => screen.queryByRole("alertdialog", { name: "Save the project first?" });
const fadesDialog = () => screen.queryByRole("dialog", { name: "Fades of \u201cChorus take\u201d" });
const fadeIn = () => screen.getByRole("textbox", { name: "Fade in (seconds)" }) as HTMLInputElement;
const enlarged = () => screen.queryByRole("dialog", { name: "Picture" });
const box = () => screen.getByLabelText("Ask Claude");

function heldBack() {
  let release = () => {};
  const gate = new Promise<void>((resolve) => (release = resolve));
  return { gate, release: () => act(async () => release()) };
}

async function askToImportWhileHeld(user: ReturnType<typeof userEvent.setup>, provider: { gate: Promise<void> | null }) {
  const { gate, release } = heldBack();
  provider.gate = gate;
  await user.click(box());
  await user.keyboard("import my vocal take{Enter}");
  return release;
}

async function claudeToldItWasCancelled(provider: ReturnType<typeof createScriptedProvider>) {
  await screen.findByText(NOTHING_IMPORTED);
  await claudeHasAnswered();
  expect(JSON.stringify(provider.requests.at(-1)!.messages.at(-1))).toContain("cancelled: nothing was imported");
}

describe("a question Claude raises while Fades is up", () => {
  async function savingFirstOverFades() {
    const bridge = createFakeBridge(withAnAudioClip);
    const provider = createScriptedProvider(asks(importCall), says(NOTHING_IMPORTED));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Vocals" }));
    const release = await askToImportWhileHeld(user, provider);
    await act(async () => {
      fireEvent.contextMenu(blockNamed("Chorus take"), { clientX: 300, clientY: 30 });
    });
    await user.click(within(screen.getByRole("menu", { name: "Clip" })).getByRole("menuitem", { name: "Fades…" }));
    await user.clear(fadeIn());
    await user.type(fadeIn(), "1.5");
    await release();
    await waitFor(() => expect(saveFirst()).not.toBeNull());
    return { provider, user };
  }

  it("is drawn on top, holds the keys, and leaves Fades inert under it", async () => {
    await savingFirstOverFades();

    expect(saveFirst()!.closest(".asked-on-top")).not.toBeNull();
    expect(zIndexOf(".dialog-backdrop.asked-on-top")).toBeGreaterThan(zIndexOf(".dialog-backdrop"));
    expect(saveFirst()!.contains(document.activeElement)).toBe(true);
    expect(fadesDialog()!.closest("[inert]")).not.toBeNull();
  });

  it("is answered alone by one Escape, and gives the keys back to Fades with what was typed in it", async () => {
    const { provider, user } = await savingFirstOverFades();

    await user.keyboard("{Escape}");

    expect(saveFirst()).toBeNull();
    expect(fadesDialog()).not.toBeNull();
    expect(fadesDialog()!.closest("[inert]")).toBeNull();
    expect(document.activeElement).toBe(fadeIn());
    expect(fadeIn().value).toBe("1.5");
    await claudeToldItWasCancelled(provider);
  });
});

describe("a question Claude raises while an enlarged picture is up", () => {
  async function savingFirstOverAPicture() {
    const bridge = createFakeBridge(withAnAudioClip);
    const provider = createScriptedProvider(says("A compressor."), asks(importCall), says(NOTHING_IMPORTED));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} pictureDrawing={drawing} />);
    const user = userEvent.setup();
    fireEvent.paste(box(), { clipboardData: { files: [new File(["png"], "plugin.png", { type: "image/png" })], types: ["Files"], getData: () => "" } });
    await screen.findByRole("img", { name: "Picture 1" });
    await user.click(box());
    await user.keyboard("what is this?{Enter}");
    await screen.findByText("A compressor.");
    await claudeHasAnswered();
    const release = await askToImportWhileHeld(user, provider);
    await user.click(screen.getByRole("button", { name: "Enlarge picture 1" }));
    await release();
    await waitFor(() => expect(saveFirst()).not.toBeNull());
    return { provider, user };
  }

  it("is drawn on top, holds the keys, and leaves the picture inert under it", async () => {
    await savingFirstOverAPicture();

    expect(saveFirst()!.closest(".asked-on-top")).not.toBeNull();
    expect(zIndexOf(".dialog-backdrop.asked-on-top")).toBeGreaterThan(zIndexOf(".chat-picture-large"));
    expect(saveFirst()!.contains(document.activeElement)).toBe(true);
    expect(enlarged()!.closest("[inert]")).not.toBeNull();
  });

  it("gives the keys back to the picture when it is cancelled with the pointer, and the picture stays up", async () => {
    const { provider, user } = await savingFirstOverAPicture();

    await user.click(within(saveFirst()!).getByRole("button", { name: "Cancel" }));

    expect(saveFirst()).toBeNull();
    expect(enlarged()).not.toBeNull();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Close picture" }));
    await claudeToldItWasCancelled(provider);
  });
});

describe("every question SAW asks", () => {
  const questions: [string, ReactElement][] = [
    ["Save the project first?", <SaveFirstDialog onSave={() => {}} onCancel={() => {}} />],
    ["Unsaved changes", <UnsavedChangesDialog name="Song" error={null} saving={false} onSave={() => {}} onDiscard={() => {}} onCancel={() => {}} />],
    ["Discard the proposal?", <DiscardProposalDialog onDiscard={() => {}} onCancel={() => {}} />],
    ["Apply what you taught to the take you just made?", <ApplyToTakeDialog onApply={() => {}} onDontApply={() => {}} />],
    ["2 tracks are muted. Export them too?", <ExportSilentDialog count={2} onLeaveOut={() => {}} onInclude={() => {}} />],
  ];

  it.each(questions)("draws %s on top of every dialog", (name, question) => {
    render(question);
    expect(screen.getByRole("alertdialog", { name: (accessible) => accessible.startsWith(name) }).closest(".asked-on-top")).not.toBeNull();
  });

  it("gives the keys back to what held them when it came, once it goes", () => {
    function Page({ asking }: { asking: boolean }) {
      return (
        <>
          <input aria-label="Typing" />
          {asking && <SaveFirstDialog onSave={() => {}} onCancel={() => {}} />}
        </>
      );
    }
    const { rerender } = render(<Page asking={false} />);
    const typing = screen.getByRole("textbox", { name: "Typing" });
    typing.focus();
    rerender(<Page asking={true} />);
    expect(saveFirst()!.contains(document.activeElement)).toBe(true);
    rerender(<Page asking={false} />);
    expect(document.activeElement).toBe(typing);
  });
});

describe("a question Claude raises while SAW asks about the take", () => {
  const takeQuestion = () => screen.queryByRole("alertdialog", { name: APPLY_QUESTION });

  async function savingFirstWhileAskedAboutTheTake() {
    const drums: ProjectView = { ...project, recordInput: "voice" };
    const bridge = createFakeBridge(drums);
    bridge.takeKept = {
      track: "Drums",
      hits: [
        { seconds: 0, pad: "kick", sound: null, colour: null, unclear: false },
        { seconds: 0.5, pad: "kick", sound: null, colour: null, unclear: true },
      ],
    };
    const provider = createScriptedProvider(asks(importCall), says(NOTHING_IMPORTED));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();
    const release = await askToImportWhileHeld(user, provider);
    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 2, unclear: 1 } }));
    await user.click(screen.getByRole("button", { name: OPENS_TEACH_YOUR_SOUNDS }));
    const window = await screen.findByRole("dialog", { name: TEACH_YOUR_SOUNDS });
    const take = await within(window).findByRole("region", { name: "Your take on Drums" });
    within(take).getByRole("button", { name: "Hit 2, Kick, unclear" }).focus();
    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(screen.getByRole("menuitem", { name: "This hit is a Snare" }));
    await user.click(within(window).getByRole("button", { name: `Close ${TEACH_YOUR_SOUNDS}` }));
    await screen.findByRole("alertdialog", { name: APPLY_QUESTION });
    await release();
    await waitFor(() => expect(saveFirst()).not.toBeNull());
    return { provider, user };
  }

  it("is asked first, and one Escape answers it alone before the take's question comes back", async () => {
    const { provider, user } = await savingFirstWhileAskedAboutTheTake();
    expect(takeQuestion()).toBeNull();

    await user.keyboard("{Escape}");

    expect(saveFirst()).toBeNull();
    expect(takeQuestion()).not.toBeNull();
    expect(takeQuestion()!.contains(document.activeElement)).toBe(true);
    await claudeToldItWasCancelled(provider);
  });
});

describe("questions that follow one another", () => {
  type Asking = "nothing" | "save first" | "discard" | "both";
  function Page({ asking }: { asking: Asking }) {
    return (
      <>
        <input aria-label="Typing" />
        {(asking === "save first" || asking === "both") && <SaveFirstDialog onSave={() => {}} onCancel={() => {}} />}
        {(asking === "discard" || asking === "both") && <DiscardProposalDialog onDiscard={() => {}} onCancel={() => {}} />}
      </>
    );
  }

  function typingThenAsked(first: Asking) {
    const page = render(<Page asking="nothing" />);
    const typing = screen.getByRole("textbox", { name: "Typing" });
    typing.focus();
    page.rerender(<Page asking={first} />);
    return { ...page, typing };
  }

  it("gives the keys back to what held them before the first, when one replaces the other", () => {
    const { rerender, typing } = typingThenAsked("save first");
    rerender(<Page asking="discard" />);
    expect(screen.getByRole("alertdialog", { name: "Discard the proposal?" }).contains(document.activeElement)).toBe(true);
    rerender(<Page asking="nothing" />);
    expect(document.activeElement).toBe(typing);
  });

  it("gives the keys back to what held them before the first, when the one under is answered first and then the one on top", () => {
    const { rerender, typing } = typingThenAsked("save first");
    rerender(<Page asking="both" />);
    rerender(<Page asking="discard" />);
    rerender(<Page asking="nothing" />);
    expect(document.activeElement).toBe(typing);
  });
});
