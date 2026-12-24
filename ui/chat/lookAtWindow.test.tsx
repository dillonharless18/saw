import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ModelEvent, ToolResult } from "../model/provider";
import { WINDOW_SEEN } from "../model/tools";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { chooseFromChatMenu } from "../testing/chatMenu";
import { asks, createScriptedProvider, says, stalls, type Script } from "../testing/scriptedProvider";
import type { PictureDrawing } from "./readPicture";
import { MOST_PICTURE_DATA_IN_A_CONVERSATION, type Size } from "./pictures";
import { NO_ROOM_FOR_THE_WINDOW } from "./windowLook";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const WINDOW_AS_IT_IS = "V0lORE9X";
const UNTIL_A_BUSY_MACHINE_HAS_CAUGHT_UP = { timeout: 5000 };
const LONGER_THAN_ALL_ITS_WAITS_MS = 3 * UNTIL_A_BUSY_MACHINE_HAS_CAUGHT_UP.timeout;

function drawingOf(window: Size): PictureDrawing {
  return {
    measure: async () => window,
    redraw: async () => "REDRAWN",
    base64Of: async () => WINDOW_AS_IT_IS,
  };
}

const LOOK = { id: "look1", name: "look_at_window", input: {} };

async function renderApp(window: Size = { width: 1200, height: 800 }) {
  const provider = createScriptedProvider(asks(LOOK), says("The mix looks balanced."));
  const bridge = createFakeBridge(project);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} pictureDrawing={drawingOf(window)} />);
  const user = userEvent.setup();
  await user.click(screen.getByLabelText("Ask Claude"));
  await user.keyboard("does my mix look balanced?{Enter}");
  await screen.findByText("The mix looks balanced.");
  return { provider, bridge, user };
}

function resultsSentBack(provider: ReturnType<typeof createScriptedProvider>): ToolResult[] {
  const sent = provider.requests[1].messages.at(-1);
  return sent?.role === "toolResults" ? sent.results : [];
}

describe("Claude looks at SAW's window", () => {
  it("gives Claude a picture of SAW's window, and only that, in the tool's result", async () => {
    const { provider, bridge } = await renderApp();

    expect(bridge.lookAtWindowCalls).toBe(1);
    const [result] = resultsSentBack(provider);
    expect(result.isError).toBe(false);
    expect(result.pictures).toEqual([{ mediaType: "image/png", data: WINDOW_AS_IT_IS }]);
    expect(result.content).toBe(WINDOW_SEEN);
  });

  it("scales a large window to what Claude reads, as a pasted picture is", async () => {
    const { provider } = await renderApp({ width: 3200, height: 2000 });

    expect(resultsSentBack(provider)[0].pictures).toEqual([{ mediaType: "image/jpeg", data: "REDRAWN" }]);
  });

  it("shows a line saying Claude looked at the window, with the picture behind a click", async () => {
    const { user } = await renderApp();

    expect(screen.queryByRole("dialog", { name: "Picture" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Claude looked at the window" }));

    const shown = await screen.findByRole("dialog", { name: "Picture" });
    expect(shown.querySelector("img")?.getAttribute("src")).toBe(`data:image/png;base64,${WINDOW_AS_IT_IS}`);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Picture" })).toBeNull());
  });

  async function askWhileItLooks(after: Parameters<typeof createScriptedProvider>[number]) {
    const provider = createScriptedProvider(asks(LOOK), after);
    const bridge = createFakeBridge(project);
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} pictureDrawing={drawingOf({ width: 1200, height: 800 })} />);
    const user = userEvent.setup();
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("does my mix look balanced?{Enter}");
    return { bridge, user };
  }

  const lookedLines = () => screen.queryAllByRole("button", { name: "Claude looked at the window" });

  it("shows the line as soon as Claude has looked, while the reply is still being written, and its picture opens", async () => {
    const { bridge, user } = await askWhileItLooks(stalls("Still looking at the mix…"));
    await screen.findByText("Still looking at the mix…");

    expect(bridge.lookAtWindowCalls).toBe(1);
    expect(lookedLines()).toHaveLength(1);
    await user.click(lookedLines()[0]);
    const shown = await screen.findByRole("dialog", { name: "Picture" });
    expect(shown.querySelector("img")?.getAttribute("src")).toBe(`data:image/png;base64,${WINDOW_AS_IT_IS}`);
  });

  it("keeps the line once when the reply is stopped after the look", async () => {
    const { user } = await askWhileItLooks(stalls("Still looking at the mix…"));
    await screen.findByText("Still looking at the mix…");

    await user.click(screen.getByRole("button", { name: "Stop" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Stop" })).toBeNull());

    expect(lookedLines()).toHaveLength(1);
  });

  it("keeps the line once when the reply fails after the look", async () => {
    await askWhileItLooks(new Error("the connection dropped"));
    await screen.findByText(/the connection dropped/);
    await waitFor(() => expect(screen.queryByRole("button", { name: "Stop" })).toBeNull());

    expect(lookedLines()).toHaveLength(1);
  });

  it("tells Claude when SAW could not take the picture, and shows no line", async () => {
    const provider = createScriptedProvider(asks(LOOK), says("I couldn't see it."));
    const bridge = createFakeBridge(project);
    bridge.lookAtWindow = async () => {
      throw "SAW's window could not be pictured.";
    };
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} pictureDrawing={drawingOf({ width: 1200, height: 800 })} />);
    const user = userEvent.setup();
    await user.click(screen.getByLabelText("Ask Claude"));
    await user.keyboard("what's on screen?{Enter}");
    await screen.findByText("I couldn't see it.");

    expect(resultsSentBack(provider)[0]).toMatchObject({ isError: true, content: "SAW's window could not be pictured." });
    expect(screen.queryByRole("button", { name: "Claude looked at the window" })).toBeNull();
  });

  it("counts the pictures waiting in the box, so a look and a later send never carry more than a conversation can", async () => {
    let pasted = () => {};
    const afterThePaste = new Promise<void>((done) => (pasted = done));
    async function* looksOnceAPictureWaits() {
      await afterThePaste;
      yield* asks(LOOK);
    }
    const provider = createScriptedProvider(looksOnceAPictureWaits, says("No room to look."));
    const bridge = createFakeBridge(project);
    const nearlyFull = "A".repeat(MOST_PICTURE_DATA_IN_A_CONVERSATION - 4);
    const drawing: PictureDrawing = {
      measure: async () => ({ width: 800, height: 600 }),
      redraw: async () => "REDRAWN",
      base64Of: async (file) => ((file as File).name === "waiting.png" ? nearlyFull : WINDOW_AS_IT_IS),
    };
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} pictureDrawing={drawing} />);
    const user = userEvent.setup();
    const box = screen.getByLabelText("Ask Claude");
    await user.click(box);
    await user.keyboard("what's on screen?{Enter}");
    fireEvent.paste(box, { clipboardData: { files: [new File(["png"], "waiting.png", { type: "image/png" })], types: ["Files"], getData: () => "" } });
    await waitFor(() => expect(screen.getByRole("group", { name: "Pictures in your message" })).toBeTruthy(), UNTIL_A_BUSY_MACHINE_HAS_CAUGHT_UP);
    pasted();
    await screen.findByText("No room to look.", {}, UNTIL_A_BUSY_MACHINE_HAS_CAUGHT_UP);

    expect(resultsSentBack(provider)[0]).toMatchObject({ isError: true, content: NO_ROOM_FOR_THE_WINDOW });
  }, LONGER_THAN_ALL_ITS_WAITS_MS);

  describe("a picture opened while Claude writes", () => {
    const WRITING = "Still looking at the mix…";
    const picture = () => screen.queryByRole("dialog", { name: "Picture" });

    function writesUntilReleased(then: ModelEvent[] | Error) {
      let release = () => {};
      const released = new Promise<void>((done) => (release = done));
      const script: Script = async function* () {
        yield { type: "text", delta: WRITING };
        await released;
        if (then instanceof Error) throw then;
        yield* then;
      };
      return { script, release };
    }

    async function openedMidReply(script: Script) {
      const app = await askWhileItLooks(script);
      await screen.findByText(WRITING);
      await app.user.click(lookedLines()[0]);
      await screen.findByRole("dialog", { name: "Picture" });
      return app;
    }

    const replyEnded = () => waitFor(() => expect(screen.queryByRole("button", { name: "Stop" })).toBeNull());

    it("stays open when the reply ends", async () => {
      const { script, release } = writesUntilReleased(says(" It looks balanced."));
      await openedMidReply(script);

      await act(async () => release());
      await screen.findByText(/It looks balanced\./);

      expect(picture()).not.toBeNull();
    });

    it("stays open when the reply is stopped, and Escape then gives the keys to the line", async () => {
      const { user } = await openedMidReply(stalls(WRITING));

      fireEvent.click(screen.getByRole("button", { name: "Stop" }));
      await replyEnded();

      expect(picture()).not.toBeNull();
      screen.getByRole("button", { name: "Close picture" }).focus();
      await user.keyboard("{Escape}");
      await waitFor(() => expect(picture()).toBeNull());
      expect(document.activeElement).toBe(lookedLines()[0]);
    });

    it("stays open when the reply fails", async () => {
      const { script, release } = writesUntilReleased(new Error("the connection dropped"));
      await openedMidReply(script);

      await act(async () => release());
      await screen.findByText(/the connection dropped/);
      await replyEnded();

      expect(picture()).not.toBeNull();
    });

    it("closes on Escape once the reply has ended, and gives the keys to the line that opened it", async () => {
      const { script, release } = writesUntilReleased(says(" It looks balanced."));
      const { user } = await openedMidReply(script);
      await act(async () => release());
      await screen.findByText(/It looks balanced\./);

      await user.keyboard("{Escape}");

      await waitFor(() => expect(picture()).toBeNull());
      expect(document.activeElement).toBe(lookedLines()[0]);
    });

    it("closes by its close button from the keyboard, with the keys back on the line", async () => {
      const { script, release } = writesUntilReleased(says(" It looks balanced."));
      const { user } = await openedMidReply(script);
      await act(async () => release());
      await screen.findByText(/It looks balanced\./);

      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Close picture" }));
      await user.keyboard("{Enter}");

      await waitFor(() => expect(picture()).toBeNull());
      expect(document.activeElement).toBe(lookedLines()[0]);
    });

    it("closes on a click on its dark ground, leaving the keys with no control", async () => {
      const { script, release } = writesUntilReleased(says(" It looks balanced."));
      const { user } = await openedMidReply(script);
      await act(async () => release());
      await screen.findByText(/It looks balanced\./);

      await user.click(picture()!);

      await waitFor(() => expect(picture()).toBeNull());
      expect(document.activeElement).toBe(document.body);
    });

    it("counts as a dialog: the strip's key leaves the chat and its line behind it, the window behind is inert, and Escape gives the keys to the line", async () => {
      const { script, release } = writesUntilReleased(says(" It looks balanced."));
      const { user } = await openedMidReply(script);
      await act(async () => release());
      await screen.findByText(/It looks balanced\./);
      const workspace = document.querySelector(".workspace")!;

      await user.keyboard("{Meta>}{Alt>}[Digit2]{/Alt}{/Meta}");

      expect(screen.queryByRole("region", { name: "Lyrics list" })).toBeNull();
      expect(workspace.hasAttribute("inert")).toBe(true);
      expect(workspace.contains(picture())).toBe(false);
      const inertAsTheLineTakesTheKeys: boolean[] = [];
      lookedLines()[0].addEventListener("focus", () => inertAsTheLineTakesTheKeys.push(workspace.hasAttribute("inert")));
      await user.keyboard("{Escape}");
      await waitFor(() => expect(picture()).toBeNull());
      expect(document.activeElement).toBe(lookedLines()[0]);
      expect(inertAsTheLineTakesTheKeys).toEqual([false]);
    });

    it("closes when the chat is cleared", async () => {
      const { script, release } = writesUntilReleased(says(" It looks balanced."));
      const { user } = await openedMidReply(script);
      await act(async () => release());
      await screen.findByText(/It looks balanced\./);

      await chooseFromChatMenu(user, "Clear chat");
      await user.click(screen.getByRole("button", { name: "Clear" }));

      await waitFor(() => expect(picture()).toBeNull());
      expect(document.querySelector(".workspace")!.hasAttribute("inert")).toBe(false);
    });

    it("keeps File ▸ Open quiet, as every sheet does, so no project opens behind it", async () => {
      const { script, release } = writesUntilReleased(says(" It looks balanced."));
      const { bridge } = await openedMidReply(script);
      await act(async () => release());
      await screen.findByText(/It looks balanced\./);
      bridge.pickedInOpenPanel = { name: "Other", project: { ...project, tempoBpm: 77 } };

      await act(async () => bridge.chooseFromFileMenu("open"));

      expect(screen.queryByRole("alertdialog", { name: "Unsaved changes" })).toBeNull();
      expect(picture()).not.toBeNull();
    });
  });
});
