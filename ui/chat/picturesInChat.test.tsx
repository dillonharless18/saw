import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { SavedChatEntry } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { zIndexOf } from "../testing/themeRules";
import { unsavedPrompt } from "../testing/unsavedPrompt";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { claudeHasAnswered } from "../testing/askClaude";
import type { PictureDrawing } from "./readPicture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SHOT = { mediaType: "image/png" as const, data: "UExVR0lO" };

const drawing: PictureDrawing = {
  measure: async () => ({ width: 800, height: 600 }),
  redraw: async () => "REDRAWN",
  base64Of: async () => SHOT.data,
};

const screenshot = (name = "plugin.png") => new File(["png"], name, { type: "image/png" });

async function renderApp(replies: (string | Script)[] = ["A compressor."], setUp: (bridge: ReturnType<typeof createFakeBridge>) => void = () => {}) {
  const provider = createScriptedProvider(...replies.map((reply) => (typeof reply === "string" ? says(reply) : reply)));
  const bridge = createFakeBridge(project);
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} pictureDrawing={drawing} />);
  return { provider, bridge, user: userEvent.setup() };
}

const box = () => screen.getByLabelText("Ask Claude");
const inTheMessage = () => screen.queryByRole("group", { name: "Pictures in your message" });
const thumbnailsAboveTheBox = () => (inTheMessage() ? within(inTheMessage()!).queryAllByRole("img") : []);
const paste = (...files: File[]) => fireEvent.paste(box(), { clipboardData: { files, types: ["Files"], getData: () => "" } });
const pasteWithText = (text: string, ...files: File[]) => fireEvent.paste(box(), { clipboardData: { files, types: ["Files", "text/plain"], getData: () => text } });

async function sentWithAPicture(user: ReturnType<typeof userEvent.setup>) {
  paste(screenshot());
  await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));
  await user.click(box());
  await user.keyboard("what is this?{Enter}");
  await screen.findByText("A compressor.");
}
const drop = (...files: File[]) => fireEvent.drop(box(), { dataTransfer: { files, types: ["Files"] } });

describe("pictures in the question box", () => {
  it("adds a pasted picture as a thumbnail above the box", async () => {
    await renderApp();

    paste(screenshot());

    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));
    expect(thumbnailsAboveTheBox()[0].getAttribute("src")).toBe(`data:image/png;base64,${SHOT.data}`);
  });

  it("adds a dropped picture as a thumbnail", async () => {
    await renderApp();

    drop(screenshot(), screenshot("second.png"));

    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(2));
  });

  it("removes a picture with its ×", async () => {
    const { user } = await renderApp();
    paste(screenshot(), screenshot("second.png"));
    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(2));

    await user.click(within(inTheMessage()!).getAllByRole("button", { name: "Remove picture" })[0]);

    expect(thumbnailsAboveTheBox()).toHaveLength(1);
  });

  it("refuses a file that is not a picture, with words", async () => {
    await renderApp();

    paste(new File(["hi"], "notes.txt", { type: "text/plain" }));

    expect((await screen.findByRole("alert")).textContent).toBe('"notes.txt" is not a picture. Paste or drop a PNG, JPEG, WebP or GIF.');
    expect(inTheMessage()).toBeNull();
  });

  it("sends the pictures with the message, so Claude sees them, and shows them in the chat", async () => {
    const { provider, user } = await renderApp();
    paste(screenshot());
    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));

    await user.click(box());
    await user.keyboard("what plugin is this?{Enter}");
    await screen.findByText("A compressor.");

    const asked = provider.requests[0].messages.at(-1);
    expect(asked).toMatchObject({ role: "user", pictures: [SHOT] });
    expect(inTheMessage()).toBeNull();
    const sent = screen.getByRole("button", { name: "Enlarge picture 1" });
    expect(sent.closest(".from-user")).not.toBeNull();
  });

  it("sends pictures alone, with no words", async () => {
    const { provider, user } = await renderApp();
    paste(screenshot());
    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));

    await user.click(box());
    await user.keyboard("{Enter}");
    await screen.findByText("A compressor.");

    expect(provider.requests[0].messages.at(-1)).toMatchObject({ role: "user", pictures: [SHOT] });
  });

  it("enlarges a sent picture on a click, and Esc puts it away", async () => {
    const { user } = await renderApp();
    paste(screenshot());
    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));
    await user.click(box());
    await user.keyboard("what is this?{Enter}");
    await screen.findByText("A compressor.");

    await user.click(screen.getByRole("button", { name: "Enlarge picture 1" }));
    const large = screen.getByRole("dialog", { name: "Picture" });
    expect(within(large).getByRole("img").getAttribute("src")).toBe(`data:image/png;base64,${SHOT.data}`);

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Picture" })).toBeNull();
  });

  it("puts the large picture away with its × or a click on it", async () => {
    const { user } = await renderApp();
    await sentWithAPicture(user);

    await user.click(screen.getByRole("button", { name: "Enlarge picture 1" }));
    await user.click(screen.getByRole("button", { name: "Close picture" }));
    expect(screen.queryByRole("dialog", { name: "Picture" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Enlarge picture 1" }));
    await user.click(screen.getByRole("dialog", { name: "Picture" }));
    expect(screen.queryByRole("dialog", { name: "Picture" })).toBeNull();
  });

  it("counts a sent picture, enlarged, as a dialog: the strip's key leaves the chat behind it, the window behind is inert, and Esc gives the keys back to its thumbnail", async () => {
    const { user } = await renderApp();
    await sentWithAPicture(user);
    const workspace = document.querySelector(".workspace")!;

    await user.click(screen.getByRole("button", { name: "Enlarge picture 1" }));
    await user.keyboard("{Meta>}{Alt>}[Digit3]{/Alt}{/Meta}");

    expect(screen.queryByRole("region", { name: "Lenses" })).toBeNull();
    expect(workspace.hasAttribute("inert")).toBe(true);
    expect(workspace.contains(screen.getByRole("dialog", { name: "Picture" }))).toBe(false);
    const thumbnail = screen.getByRole("button", { name: "Enlarge picture 1" });
    const inertAsTheThumbnailTakesTheKeys: boolean[] = [];
    thumbnail.addEventListener("focus", () => inertAsTheThumbnailTakesTheKeys.push(workspace.hasAttribute("inert")));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Picture" })).toBeNull();
    expect(document.activeElement).toBe(thumbnail);
    expect(inertAsTheThumbnailTakesTheKeys).toEqual([false]);
  });

  it("asks about unsaved changes over an enlarged picture when SAW is quit, and Escape cancels the question and leaves the picture up", async () => {
    const bridge = createFakeBridge({ ...project, unsaved: true });
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider(says("A compressor."))} pictureDrawing={drawing} />);
    const user = userEvent.setup();
    await sentWithAPicture(user);
    await user.click(screen.getByRole("button", { name: "Enlarge picture 1" }));

    await act(async () => bridge.requestQuit());

    const question = unsavedPrompt()!;
    expect(question.contains(document.activeElement)).toBe(true);
    await user.keyboard("{Escape}");
    expect(unsavedPrompt()).toBeNull();
    expect(bridge.quitCalls).toBe(0);
    expect(screen.getByRole("dialog", { name: "Picture" })).toBeTruthy();
  });

  it("draws the question SAW asks before leaving over an enlarged picture", () => {
    expect(zIndexOf(".dialog-backdrop.over-the-loading-screen")).toBeGreaterThan(zIndexOf(".chat-picture-large"));
  });

  it("takes the pictures of a paste that also carries text, and lets the text into the box", async () => {
    await renderApp();

    const textGoesIn = pasteWithText("Cell A1", screenshot());

    expect(textGoesIn).toBe(true);
    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));
  });

  it("sends a message with pictures to Claude as it works while a question card waits, leaving the card not answered, since a card takes words only", async () => {
    const asking = { id: "q1", name: "ask_user", input: { questions: [{ question: "How fast?", choices: [{ label: "Keep 100 BPM", line: "" }, { label: "Push to 112 BPM", line: "" }], recommended: -1 }] } };
    const { provider, user } = await renderApp([asks(asking), "A compressor."]);
    await user.click(box());
    await user.keyboard("make the chorus lift{Enter}");
    await screen.findByRole("group", { name: "Claude asks" });
    expect(screen.getByText(/Enter answers Claude's question with this/)).toBeTruthy();

    paste(screenshot());
    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));
    expect(screen.getByText(/Enter sends this to Claude as it works/)).toBeTruthy();
    await user.click(box());
    await user.keyboard("like this plugin{Enter}");
    await screen.findByText("A compressor.");
    await claudeHasAnswered();

    expect(within(await screen.findByRole("group", { name: "Claude asks" })).getByText("Not answered")).toBeTruthy();
    expect(provider.requests.at(-1)?.messages.at(-1)).toMatchObject({ role: "user", pictures: [SHOT] });
  });

  it("keeps the pictures with the chat and shows them in the earlier conversation", async () => {
    const earlier: SavedChatEntry[] = [{ from: "user", text: "what is this?", pictures: [SHOT] }];
    const { bridge, user } = await renderApp(["A compressor."], (fake) => {
      fake.savedAs = "Song";
      fake.chats.Song = earlier;
    });

    expect(await screen.findByRole("button", { name: "Enlarge picture 1" })).toBeTruthy();

    paste(screenshot());
    await waitFor(() => expect(thumbnailsAboveTheBox()).toHaveLength(1));
    await user.click(box());
    await user.keyboard("and this?{Enter}");
    await screen.findByText("A compressor.");

    await waitFor(() => expect(bridge.chatSaves.at(-1)?.find((entry) => entry.text === "and this?")?.pictures).toEqual([SHOT]));
  });
});
