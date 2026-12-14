import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NoteView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, doubleClick, high, low, onHigh, onLow, pressKey, project, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const sungLow: NoteView = { ...low, lyric: "twin" };
const sung = { ...project, notes: [sungLow, high] };

async function renderApp(bridge = createFakeBridge(sung)) {
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas };
}

async function doubleClickNote(canvas: HTMLElement, at: object) {
  await doubleClick(canvas, at);
  await act(async () => {
    fireEvent.doubleClick(canvas, at);
  });
}

const box = () => screen.queryByRole("textbox", { name: /^Lyric of/ }) as HTMLInputElement | null;
const lyrics = (notes: { noteId: number; lyric: string }[]) => ({
  type: "setLyrics",
  notes: notes.map(({ noteId, lyric }) => ({ clipId: 1, noteId, lyric })),
});

describe("a note's lyric, typed in the roll", () => {
  it("opens on a double-clicked note in a box holding its lyric, focused and chosen", async () => {
    const { canvas } = await renderApp();

    await doubleClickNote(canvas, onLow);

    expect(box()?.value).toBe("twin");
    expect(box()?.getAttribute("aria-label")).toBe("Lyric of the D3");
    expect(document.activeElement).toBe(box());
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("is set by Enter as one edit, and the box closes", async () => {
    const { bridge, canvas } = await renderApp();
    await doubleClickNote(canvas, onLow);

    await userEvent.type(box()!, "star{Enter}", { skipClick: true });

    expect(bridge.commands).toEqual([lyrics([{ noteId: 1, lyric: "star" }])]);
    expect(box()).toBeNull();
  });

  it("moves on to the next note with Tab, setting what was typed, and back with Shift-Tab", async () => {
    const { bridge, canvas } = await renderApp();
    await doubleClickNote(canvas, onLow);

    await userEvent.type(box()!, "kle{Tab}", { skipClick: true });
    expect(box()?.value).toBe("");
    await userEvent.type(box()!, "lit{Shift>}{Tab}{/Shift}", { skipClick: true });

    expect(bridge.commands).toEqual([lyrics([{ noteId: 1, lyric: "kle" }]), lyrics([{ noteId: 2, lyric: "lit" }])]);
    expect(box()?.value).toBe("twin");
  });

  it("closes with Tab past the last note", async () => {
    const { canvas } = await renderApp();
    await doubleClickNote(canvas, onHigh);

    await userEvent.type(box()!, "{Tab}");

    expect(box()).toBeNull();
  });

  it("changes nothing on Escape, or when left as it was", async () => {
    const { bridge, canvas } = await renderApp();
    await doubleClickNote(canvas, onLow);
    await userEvent.type(box()!, "zzz{Escape}");
    await doubleClickNote(canvas, onLow);
    await userEvent.type(box()!, "{Enter}");

    expect(bridge.commands).toEqual([]);
  });

  it("is cleared when the box is emptied", async () => {
    const { bridge, canvas } = await renderApp();
    await doubleClickNote(canvas, onLow);

    await userEvent.clear(box()!);
    await userEvent.type(box()!, "{Enter}");

    expect(bridge.commands).toEqual([lyrics([{ noteId: 1, lyric: "" }])]);
  });

  it("takes no more than a note holds", async () => {
    const { canvas } = await renderApp();
    await doubleClickNote(canvas, onHigh);

    await userEvent.type(box()!, "a".repeat(40));

    expect(box()?.value).toBe("a".repeat(31));
  });

  it("opens with L on the earliest note chosen", async () => {
    const { canvas } = await renderApp();
    await click(canvas, onHigh);
    await click(canvas, onLow, { shiftKey: true });

    await pressKey("l");

    expect(box()?.value).toBe("twin");
  });
});

describe("a lyric copied with its note", () => {
  it("is pasted with it", async () => {
    const { bridge, canvas } = await renderApp();
    await click(canvas, onLow);

    await pressKey("c", { metaKey: true });
    await pressKey("v", { metaKey: true });

    expect(bridge.batches).toEqual([[expect.objectContaining({ type: "addNote", pitch: low.pitch, lyric: "twin" })]]);
  });
});
