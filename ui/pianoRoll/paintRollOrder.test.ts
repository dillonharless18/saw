import { describe, expect, it } from "vitest";

import type { LiveNoteView, NoteView, ProjectView, ProposalView } from "../bridge";
import { emptyProject } from "../testing/fakeBridge";
import { semitoneRows, type Viewport } from "./geometry";
import { paintRoll, ROLL_COLOUR_TOKENS } from "./paintRoll";
import { rollPicture, type Colours } from "./rollPicture";

const BAR = 3_840;
const vp: Viewport = { startTick: 0, endTick: 2 * BAR, rows: semitoneRows({ lowPitch: 48, highPitch: 71 }), width: 768, height: 480 };
const sung: NoteView = { clipId: 1, noteId: 1, trackId: 1, pitch: 60, startTick: 0, durationTicks: 960, velocity: 100, lyric: "la" };
const played: LiveNoteView = { pitch: 60, startTick: 240, durationTicks: 480, velocity: 127 };
const overBarTwo: ProposalView = {
  id: 1,
  variations: [],
  pickedForAll: null,
  tracks: [],
  parts: [{ trackId: 1, range: { startTick: BAR, endTick: 2 * BAR }, removed: [], added: [], clips: [] }],
  hearing: "proposal",
  notApplied: null,
};
const project: ProjectView = { ...emptyProject, trackId: 1, lengthTicks: 2 * BAR, notes: [sung], proposal: overBarTwo };
const colours = Object.fromEntries(Object.keys(ROLL_COLOUR_TOKENS).map((colour) => [colour, colour])) as Colours;

function callsOf(picture: ReturnType<typeof rollPicture>): string[] {
  const calls: string[] = [];
  const ctx = new Proxy(
    {},
    {
      get: (_, name) => (...args: unknown[]) => calls.push(`${String(name)}(${args.map(String).join(", ")})`),
      set: (_, name, value) => {
        calls.push(`${String(name)} = ${String(value)}`);
        return true;
      },
    },
  ) as CanvasRenderingContext2D;
  paintRoll(ctx, colours, picture);
  return calls;
}

describe("the order the roll is painted in", () => {
  it("writes a word over the live note lying on it, and then shades it with the bars outside a proposal", () => {
    const picture = rollPicture({ project, behind: [], marked: [], live: [played], vp, playheadTick: 0, selection: [], drag: null, grid: 240, cycle: { startTick: 0, endTick: 0 }, rows: [], gutter: 0 });
    const calls = callsOf(picture);
    const { rect } = picture.live[0];
    const liveAt = calls.indexOf(`fillRect(${rect.x}, ${rect.y}, ${rect.width}, ${rect.height})`);
    const wordsAt = calls.flatMap((call, place) => (call.startsWith("fillText(la") ? [place] : []));
    const shadeAt = calls.indexOf("fillStyle = outsideProposal");
    expect(liveAt).toBeGreaterThan(-1);
    expect(wordsAt.filter((place) => place < liveAt).length).toBeGreaterThan(0);
    expect(wordsAt.filter((place) => place > liveAt).length).toBeGreaterThan(0);
    expect(shadeAt).toBeGreaterThan(Math.max(...wordsAt));
  });
});
