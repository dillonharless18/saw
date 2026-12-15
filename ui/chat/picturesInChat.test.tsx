import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { SavedChatEntry } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, says } from "../testing/scriptedProvider";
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

async function renderApp(replies: string[] = ["A compressor."], setUp: (bridge: ReturnType<typeof createFakeBridge>) => void = () => {}) {
  const provider = createScriptedProvider(...replies.map((reply) => says(reply)));
  const bridge = createFakeBridge(project);
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} pictureDrawing={drawing} />);
  return { provider, bridge, user: userEvent.setup() };
}

const box = () => screen.getByLabelText("Ask Claude");
const inTheMessage = () => screen.queryByRole("group", { name: "Pictures in your message" });
const thumbnailsAboveTheBox = () => (inTheMessage() ? within(inTheMessage()!).queryAllByRole("img") : []);
const paste = (...files: File[]) => fireEvent.paste(box(), { clipboardData: { files, types: ["Files"], getData: () => "" } });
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
