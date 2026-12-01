import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { ChatSaved, SavedChatEntry } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import type { Entry } from "./entries";
import { useSavedConversation } from "./savedConversation";

afterEach(cleanup);

interface HeldWrite {
  entries: SavedChatEntry[];
  answer(outcome: ChatSaved): void;
  fail(why: string): void;
}

interface Shown {
  entries: Entry[];
  musicUnsaved: boolean;
  keptKey?: string;
}

const NOTHING_KEPT_YET = "[]";

const MUSIC_SAVED = false;
const MUSIC_UNSAVED = true;

const said = (...texts: string[]): Entry[] => texts.map((text, id) => ({ id, from: "user", text }));
const saved = (...texts: string[]): SavedChatEntry[] => texts.map((text) => ({ from: "user", text }));

async function renderHoldingEveryWrite(first: Shown) {
  const bridge = createFakeBridge();
  const held: HeldWrite[] = [];
  bridge.saveChat = (entries) =>
    new Promise<ChatSaved>((resolve, reject) => held.push({ entries, answer: resolve, fail: reject }));
  const waitingForFirstSave: boolean[] = [];
  const onWaitingForFirstSave = (waiting: boolean) => void waitingForFirstSave.push(waiting);
  const view = renderHook(
    (shown: Shown) => useSavedConversation({ bridge, accepted: [], doneSteps: [], onWaitingForFirstSave, keptKey: NOTHING_KEPT_YET, ...shown }),
    { initialProps: first },
  );
  await waitFor(() => expect(held).toHaveLength(1));
  return { ...view, held, waitingForFirstSave };
}

describe("what is kept with the conversation", () => {
  it("is written when it changes though the conversation has not", async () => {
    const { rerender, held } = await renderHoldingEveryWrite({ entries: said("a"), musicUnsaved: MUSIC_SAVED });
    await act(async () => held[0].answer("written"));

    rerender({ entries: said("a"), musicUnsaved: MUSIC_SAVED, keptKey: "[1]" });
    await waitFor(() => expect(held).toHaveLength(2));
    expect(held[1].entries).toEqual(saved("a"));

    rerender({ entries: said("a"), musicUnsaved: MUSIC_SAVED, keptKey: "[1]" });
    await act(async () => {});
    expect(held).toHaveLength(2);
  });
});

describe("writes of the conversation under way at once", () => {
  it("keep the answer of the write started last, though an older write is answered after it", async () => {
    const { rerender, held, waitingForFirstSave } = await renderHoldingEveryWrite({ entries: said("a"), musicUnsaved: MUSIC_SAVED });
    rerender({ entries: said("a", "b"), musicUnsaved: MUSIC_SAVED });
    await waitFor(() => expect(held).toHaveLength(2));

    await act(async () => held[1].answer("waitingForFirstSave"));
    expect(waitingForFirstSave.at(-1)).toBe(true);
    await act(async () => held[0].answer("written"));
    expect(waitingForFirstSave.at(-1)).toBe(true);
  });

  it("write what waited for the music only once the last of them is answered", async () => {
    const { rerender, held } = await renderHoldingEveryWrite({ entries: said("a"), musicUnsaved: MUSIC_UNSAVED });
    await act(async () => held[0].answer("waitingForMusicSave"));
    rerender({ entries: said("a", "b"), musicUnsaved: MUSIC_UNSAVED });
    rerender({ entries: said("a", "b", "c"), musicUnsaved: MUSIC_UNSAVED });
    await waitFor(() => expect(held).toHaveLength(3));
    rerender({ entries: said("a", "b", "c"), musicUnsaved: MUSIC_SAVED });

    await act(async () => held[1].answer("waitingForMusicSave"));
    expect(held).toHaveLength(3);
    await act(async () => held[2].answer("waitingForMusicSave"));
    expect(held).toHaveLength(4);
    expect(held[3].entries).toEqual(saved("a", "b", "c"));
  });
});

describe("a write that fails while what waited for the music waits on it", () => {
  it("says why, and is followed by writing what waited", async () => {
    const { result, rerender, held } = await renderHoldingEveryWrite({ entries: said("a"), musicUnsaved: MUSIC_UNSAVED });
    await act(async () => held[0].answer("waitingForMusicSave"));
    rerender({ entries: said("a", "b"), musicUnsaved: MUSIC_UNSAVED });
    await waitFor(() => expect(held).toHaveLength(2));
    rerender({ entries: said("a", "b"), musicUnsaved: MUSIC_SAVED });
    expect(held).toHaveLength(2);

    await act(async () => held[1].fail("The disk is full"));
    expect(result.current.storageError).toBe("The disk is full");
    expect(held).toHaveLength(3);
    expect(held[2].entries).toEqual(saved("a", "b"));
  });
});

describe("what save answers", () => {
  it("tells a write that waits for the music apart from one that was written, and says why one failed", async () => {
    const { result, held } = await renderHoldingEveryWrite({ entries: said("a"), musicUnsaved: MUSIC_UNSAVED });
    await act(async () => held[0].answer("waitingForMusicSave"));

    const answers: unknown[] = [];
    for (const answer of [
      (write: HeldWrite) => write.answer("waitingForMusicSave"),
      (write: HeldWrite) => write.answer("written"),
      (write: HeldWrite) => write.fail("the disk is full"),
    ]) {
      const saving = result.current.save().then((saved) => answers.push(saved));
      await waitFor(() => expect(held.length).toBeGreaterThan(answers.length + 1));
      await act(async () => answer(held.at(-1)!));
      await act(async () => saving);
    }
    expect(answers).toEqual(["waitingForMusicSave", "written", { failed: "the disk is full" }]);
  });
});
