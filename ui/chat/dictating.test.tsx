import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import type { DictationAnswer } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, says } from "../testing/scriptedProvider";
import { MIC_REFUSED } from "../voiceNotices";
import { DICTATION_FAILED, DICTATION_OFF, NOT_ON_DEVICE, NOT_WHILE_RECORDING, SILENCE_ENDS_DICTATION_MS, SPEECH_REFUSED } from "./dictation";

beforeEach(useFixedRollSize);
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function renderApp() {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(says("Done."));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const chatBox = () => screen.getByLabelText<HTMLTextAreaElement>("Ask Claude");
const micButton = () => screen.getByRole("button", { name: "Dictate" });
const listening = () => micButton().getAttribute("aria-pressed") === "true";
const said = () => [...document.querySelectorAll("[data-entry]")].map((entry) => entry.textContent);

async function hear(bridge: ReturnType<typeof createFakeBridge>, words: string) {
  await act(async () => bridge.hears(words));
}

async function pressMic() {
  await act(async () => fireEvent.click(micButton()));
}

describe("the mic button in the chat box", () => {
  it("starts listening, shows it, and stops on a second press", async () => {
    const { bridge } = await renderApp();

    await pressMic();
    expect(listening()).toBe(true);
    expect(micButton().textContent).toContain("Listening");
    expect(bridge.dictationStarts).toBe(1);

    await pressMic();
    expect(listening()).toBe(false);
    expect(bridge.dictationStops).toBe(1);
  });

  it("pressed to stop, leaves the cursor in the box", async () => {
    const { user } = await renderApp();
    await user.click(chatBox());
    await pressMic();

    await user.click(micButton());

    expect(listening()).toBe(false);
    expect(document.activeElement).toBe(chatBox());
  });

  it("a start overtaken by a second press is stopped when it answers, and the second one listens", async () => {
    const { bridge } = await renderApp();
    const answers: ((answer: DictationAnswer) => void)[] = [];
    bridge.startDictation = () => new Promise((answer) => answers.push(answer));
    await pressMic();
    await pressMic();

    await act(async () => answers[0]("listening"));
    expect(bridge.dictationStops).toBe(1);
    expect(listening()).toBe(false);

    await act(async () => answers[1]("listening"));
    expect(listening()).toBe(true);
    expect(bridge.dictationStops).toBe(1);
  });

  it("stops on Esc in the box, keeping the words", async () => {
    const { bridge, user } = await renderApp();
    await user.click(chatBox());
    await pressMic();
    await hear(bridge, "make it louder");

    await user.keyboard("{Escape}");

    expect(listening()).toBe(false);
    expect(bridge.dictationStops).toBe(1);
    expect(chatBox().value).toBe("make it louder");
  });
});

describe("⇧⌘D", () => {
  const pressDictationKey = (user: ReturnType<typeof userEvent.setup>) => user.keyboard("{Shift>}{Meta>}D{/Meta}{/Shift}");

  it("pressed away from the chat box, moves focus to the box and starts listening; pressed again, stops", async () => {
    const { bridge, user } = await renderApp();
    (document.activeElement as HTMLElement).blur();

    await pressDictationKey(user);
    expect(document.activeElement).toBe(chatBox());
    await waitFor(() => expect(listening()).toBe(true));
    await hear(bridge, "make it louder");

    await pressDictationKey(user);
    expect(listening()).toBe(false);
    expect(bridge.dictationStops).toBe(1);
    expect(chatBox().value).toBe("make it louder");
  });

  it("held down, starts listening once and stops nothing", async () => {
    const { bridge, user } = await renderApp();

    await user.keyboard("{Shift>}{Meta>}{D>3/}{/Meta}{/Shift}");

    await waitFor(() => expect(listening()).toBe(true));
    expect(bridge.dictationStarts).toBe(1);
    expect(bridge.dictationStops).toBe(0);
  });

  it("the Dictate button is disabled during a count-in, as while recording", async () => {
    const { bridge } = await renderApp();

    await act(async () => bridge.emitTransport({ playing: false, recording: false, countInBeat: 2 }));

    expect((micButton() as HTMLButtonElement).disabled).toBe(true);
  });

  it("while recording, says dictation waits instead of listening", async () => {
    const { bridge, user } = await renderApp();
    await act(async () => bridge.emitTransport({ playing: true, recording: true, countInBeat: null }));
    bridge.dictationAnswer = "recording";

    await pressDictationKey(user);

    expect(listening()).toBe(false);
    await waitFor(() => expect(screen.getByRole("alert").textContent).toBe(NOT_WHILE_RECORDING));
  });

  it("is named by the hint line and the mic button's tooltip, before and while listening", async () => {
    await renderApp();
    const hint = () => screen.getByText(/Enter sends|Enter to send/).textContent;

    expect(hint()).toContain("⇧⌘D to talk");
    expect(micButton().title).toBe("Talk into the box (⇧⌘D)");

    await pressMic();
    expect(hint()).toContain("press Listening, ⇧⌘D or Esc to stop");
    expect(micButton().title).toBe("Listening: press again, ⇧⌘D or Esc to stop");
  });
});

describe("words heard go in the box", () => {
  it("land at the cursor as they are heard, each partial replacing the last, and nothing is sent until Enter", async () => {
    const { bridge, provider, user } = await renderApp();
    await user.click(chatBox());
    await pressMic();

    await hear(bridge, "make the");
    expect(chatBox().value).toBe("make the");
    await hear(bridge, "make the base");
    await hear(bridge, "make the bass louder");
    expect(chatBox().value).toBe("make the bass louder");
    expect(said()).toEqual([]);
    expect(provider.requests).toHaveLength(0);

    await user.keyboard("{Enter}");

    expect(await screen.findByText("Done.")).toBeTruthy();
    expect(said()[0]).toBe("make the bass louder");
    expect(JSON.stringify(provider.requests[0].messages)).toContain("make the bass louder");
    expect(listening()).toBe(false);
  });

  it("stopping keeps the words; starting again adds the next ones after them, replacing nothing", async () => {
    const { bridge, user } = await renderApp();
    await user.click(chatBox());
    await pressMic();
    await hear(bridge, "make the bass louder");
    await pressMic();

    await pressMic();
    await hear(bridge, "and brighter");

    expect(chatBox().value).toBe("make the bass louder and brighter");
    expect(chatBox().selectionStart).toBe("make the bass louder and brighter".length);
  });

  it("words the recogniser sends after a stop are not put in the box", async () => {
    const { bridge, user } = await renderApp();
    await user.click(chatBox());
    await pressMic();
    await hear(bridge, "make the bass louder");
    await pressMic();

    bridge.dictating = true;
    await hear(bridge, "make the bass louder please");

    expect(chatBox().value).toBe("make the bass louder");
    expect(listening()).toBe(false);
  });

  it("a moved cursor takes the next words where it is", async () => {
    const { bridge, user } = await renderApp();
    await user.click(chatBox());
    await user.keyboard("make louder");
    chatBox().setSelectionRange(5, 5);

    await pressMic();
    await hear(bridge, "the bass");

    expect(chatBox().value).toBe("make the bass louder");
    expect(chatBox().selectionStart).toBe("make the bass".length);
  });

  it("after a stop, a cursor moved into the words takes the next ones there", async () => {
    const { bridge, user } = await renderApp();
    await user.click(chatBox());
    await pressMic();
    await hear(bridge, "make louder");
    await pressMic();
    chatBox().setSelectionRange(5, 5);

    await pressMic();
    await hear(bridge, "the bass");

    expect(chatBox().value).toBe("make the bass louder");
  });

  it("typing in the box while listening stops dictation and keeps everything", async () => {
    const { bridge, user } = await renderApp();
    await user.click(chatBox());
    await pressMic();
    await hear(bridge, "make it louder");

    await user.keyboard("!");
    await hear(bridge, "something else");

    expect(listening()).toBe(false);
    expect(chatBox().value).toBe("make it louder!");
  });
});

describe("what stops dictation", () => {
  it("Play stops it", async () => {
    const { bridge } = await renderApp();
    await pressMic();

    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Play" })));

    expect(listening()).toBe(false);
    expect(bridge.dictationStops).toBe(1);
  });

  it("Record stops it, by button or by R", async () => {
    const { bridge, user } = await renderApp();
    await pressMic();
    await act(async () => fireEvent.click(screen.getByRole("button", { name: /Record/ })));
    expect(listening()).toBe(false);

    await act(async () => bridge.emitTransport({ playing: false, recording: false, countInBeat: null }));
    await pressMic();
    (document.activeElement as HTMLElement).blur();
    await user.keyboard("r");

    expect(listening()).toBe(false);
    expect(bridge.dictationStops).toBe(2);
  });

  it("cannot start while recording", async () => {
    const { bridge } = await renderApp();
    await act(async () => bridge.emitTransport({ playing: true, recording: true, countInBeat: null }));

    expect(micButton().hasAttribute("disabled")).toBe(true);
  });

  it("one minute with no speech stops it, and each words heard starts the minute again", async () => {
    const { bridge } = await renderApp();
    vi.useFakeTimers();
    await pressMic();

    await act(async () => vi.advanceTimersByTime(SILENCE_ENDS_DICTATION_MS - 1_000));
    await hear(bridge, "make it");
    await act(async () => vi.advanceTimersByTime(SILENCE_ENDS_DICTATION_MS - 1_000));
    expect(listening()).toBe(true);

    await act(async () => vi.advanceTimersByTime(1_000));
    expect(listening()).toBe(false);
    expect(bridge.dictationStops).toBe(1);
  });
});

describe("when dictation cannot start or has to end", () => {
  it.each([
    ["a refused permission", "refused", SPEECH_REFUSED],
    ["no on-device recognition", "notOnDevice", NOT_ON_DEVICE],
  ] as const)("%s shows its notice and leaves the box as it was", async (_, answer, notice) => {
    const { bridge, user } = await renderApp();
    bridge.dictationAnswer = answer;
    await user.click(chatBox());
    await user.keyboard("make it");

    await pressMic();
    await hear(bridge, "louder");

    expect(screen.getByRole("alert").textContent).toBe(notice);
    expect(listening()).toBe(false);
    expect(chatBox().value).toBe("make it");
  });

  it.each([
    ["the mic refused", "micRefused", MIC_REFUSED],
    ["the recogniser failing", "failed", DICTATION_FAILED],
    ["macOS Dictation turned off", "dictationOff", DICTATION_OFF],
    ["Apple refusing for another reason", { stopped: "Failed to initialize recognizer" }, "Dictation stopped: Failed to initialize recognizer"],
  ] as const)("%s ends it with a notice, keeping the words", async (_, why, notice) => {
    const { bridge } = await renderApp();
    await pressMic();
    await hear(bridge, "make it louder");

    await act(async () => bridge.endsDictation(why));

    expect(listening()).toBe(false);
    expect(screen.getByRole("alert").textContent).toBe(notice);
    expect(chatBox().value).toBe("make it louder");
  });

  it("starting again clears the notice", async () => {
    const { bridge } = await renderApp();
    bridge.dictationAnswer = "refused";
    await pressMic();
    bridge.dictationAnswer = "listening";

    await pressMic();

    expect(screen.queryByText(SPEECH_REFUSED)).toBeNull();
    expect(listening()).toBe(true);
  });
});
