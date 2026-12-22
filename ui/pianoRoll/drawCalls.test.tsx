import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import type { NoteRef, NoteView, ProjectView, ProposalView, ProposedNote, RepeatView } from "../bridge";
import { useCanvasStandIn } from "../testing/canvasStandIn";
import { clipOverBars, PADS, track } from "../testing/fakeBridge";
import { FIXED_ROLL_HEIGHT, FIXED_ROLL_WIDTH, GRID_STEP, GUTTER, high, low, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { NO_VIEW_REQUEST, PAD_GUTTER, PianoRoll, type ClipGestures, type PianoRollProps } from "./PianoRoll";
import { velocityAlpha } from "./rollPicture";
import type { View } from "./view";

const THEME_TOKENS = [
  "--surface",
  "--key-white",
  "--key-black",
  "--grid-line",
  "--grid-bar-line",
  "--text",
  "--text-muted",
  "--keyboard-white",
  "--keyboard-black",
  "--note",
  "--note-selected",
  "--note-ghost",
  "--note-behind",
  "--note-proposed",
  "--playhead",
  "--cycle-region",
  "--cycle-region-off",
  "--clip-gap",
  "--clip-edge-held",
  "--scale-marker",
  "--scale-root-line",
];

beforeEach(() => {
  useFixedRollSize();
  for (const token of THEME_TOKENS) document.documentElement.style.setProperty(token, token.slice(2));
});
afterEach(() => {
  cleanup();
  for (const token of THEME_TOKENS) document.documentElement.style.removeProperty(token);
});

const BAR = project.ticksPerBar;
const NO_CLIP_GESTURES: ClipGestures = {
  onSelectClip: () => {},
  onRenameClip: async () => true,
  onDropClip: () => {},
  tracksToSendTo: [],
  onMoveClipToTrack: () => {},
  onCopyClipToTrack: () => {},
  onResizeClip: () => {},
  onLoopClip: () => {},
  onFadeClip: () => {},
  onCrossfadeClip: () => {},
  onSetClipFades: () => {},
  onRepeatsPressed: () => {},
  onDrawClip: () => {},
};
const FIXED_ROLL_GRID_WIDTH = FIXED_ROLL_WIDTH - GUTTER;
const coveredByOneClip = [track(1, "Synth", { clips: [clipOverBars(1, "Synth", 1, project.lengthBars, BAR)] })];
const withAGapInBar2 = [track(1, "Synth", { clips: [clipOverBars(1, "Synth", 1, 1, BAR)] })];
const middle: NoteView = { clipId: 1, noteId: 3, trackId: 1, pitch: 60, startTick: 1_920, durationTicks: 480, velocity: 40, lyric: "" };
const other: NoteView = { clipId: 9, noteId: 1, trackId: 2, pitch: 55, startTick: 960, durationTicks: 1_920, velocity: 100, lyric: "" };
const inC: ProjectView = {
  ...project,
  tracks: coveredByOneClip,
  notes: [low, middle, high],
  key: { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] },
  cycleRange: { startTick: 960, endTick: 4_800 },
};

function proposalAdding(added: ProposedNote[]): ProposalView {
  const heard = proposalHearing("proposal");
  return { ...heard, parts: heard.parts.map((part) => ({ ...part, added })) };
}

function proposalHearing(hearing: ProposalView["hearing"]): ProposalView {
  return {
    id: 1,
    variations: [{ label: "" }],
    pickedForAll: 0,
    tracks: [],
    parts: [
      {
        trackId: 1,
        range: { startTick: 0, endTick: 7_680 },
        removed: [ref(middle)],
        added: [{ pitch: 64, startTick: 2_400, durationTicks: 720, velocity: 90, lyric: "" }],
        clips: [],
      },
    ],
    hearing,
    notApplied: null,
  };
}

const hit = (noteId: number, pitch: number, startTick: number): NoteView => ({
  clipId: 2,
  noteId,
  trackId: 1,
  pitch,
  startTick,
  durationTicks: GRID_STEP,
  velocity: 100, lyric: "",
});
const beat: ProjectView = { ...project, tracks: coveredByOneClip, notes: [hit(1, PADS[0].pitch, 0), hit(2, PADS[2].pitch, 960), hit(3, PADS[6].pitch, 1_200)] };

describe("the roll's drawing calls", () => {
  let frame: string[] = [];
  const onRoll = (canvas: HTMLCanvasElement) => canvas.getAttribute("aria-label") !== "Ruler";
  const shown = (value: unknown) => (Array.isArray(value) ? JSON.stringify(value) : String(value));
  useCanvasStandIn(
    (method, args, canvas) => {
      if (!onRoll(canvas)) return;
      if (method === "setTransform") frame = [];
      frame.push(`${method}(${args.map(shown).join(", ")})`);
    },
    (property, value, canvas) => {
      if (onRoll(canvas)) frame.push(`${property} = ${shown(value)}`);
    },
  );

  function renderRoll(props: Partial<PianoRollProps> = {}) {
    frame = [];
    render(
      <PianoRoll
        project={inC}
        playheadTick={1_000}
        selection={[]}
        selectedClip={null}
        grid={GRID_STEP}
        pencil={false}
        onEdit={() => {}}
        onSelect={() => {}}
        clipGestures={NO_CLIP_GESTURES}
        onSeek={() => {}}
        playing={false}
        viewRequest={NO_VIEW_REQUEST}
        {...props}
      />,
    );
    return screen.getByLabelText(props.pads ? "Step grid" : "Piano roll");
  }

  async function pressAndMove(canvas: HTMLElement, from: { clientX: number; clientY: number }, to: { clientX: number; clientY: number }) {
    await act(async () => {
      fireEvent.mouseDown(canvas, { button: 0, ...from });
      fireEvent.mouseMove(window, to);
    });
  }

  it("draws notes in a key over the cycle, with the other tracks' notes behind and the playhead", () => {
    renderRoll({ behind: [other] });
    expect(frame).toMatchSnapshot();
  });

  it("shades the bars of the shown track no clip covers, under the cycle", () => {
    renderRoll({ project: { ...inC, tracks: withAGapInBar2 } });
    const gapAt = frame.indexOf("fillStyle = clip-gap");
    expect(gapAt).toBeGreaterThan(-1);
    expect(frame[gapAt + 1]).toBe(`fillRect(${FIXED_ROLL_GRID_WIDTH / 2}, 0, ${FIXED_ROLL_GRID_WIDTH / 2}, ${FIXED_ROLL_HEIGHT})`);
    expect(frame.indexOf("fillStyle = cycle-region")).toBeGreaterThan(gapAt);
    expect(frame.filter((call) => call === "fillStyle = clip-gap")).toHaveLength(1);
  });

  it("shades the cycle over the roll in the usual colour when it is on", () => {
    renderRoll();
    const shadeAt = frame.indexOf("fillStyle = cycle-region");
    expect(frame[shadeAt + 1]).toBe(`fillRect(${FIXED_ROLL_GRID_WIDTH / 8}, 0, ${FIXED_ROLL_GRID_WIDTH / 2}, ${FIXED_ROLL_HEIGHT})`);
    expect(frame).not.toContain("fillStyle = cycle-region-off");
  });

  it("shades the cycle over the roll faint, where it was, when the cycle is off", () => {
    renderRoll({ project: { ...inC, cycleOn: false } });
    const shadeAt = frame.indexOf("fillStyle = cycle-region-off");
    expect(frame[shadeAt + 1]).toBe(`fillRect(${FIXED_ROLL_GRID_WIDTH / 8}, 0, ${FIXED_ROLL_GRID_WIDTH / 2}, ${FIXED_ROLL_HEIGHT})`);
    expect(frame).not.toContain("fillStyle = cycle-region");
  });

  it("draws notes played live in the note colour, fainter than a note, over the notes and under the playhead", () => {
    renderRoll({ live: [{ pitch: 64, startTick: 2_880, durationTicks: 480, velocity: 100 }] });
    const lastNoteAt = frame.lastIndexOf(`globalAlpha = ${velocityAlpha(middle.velocity)}`);
    const liveAt = frame.lastIndexOf("fillStyle = note");
    expect(liveAt).toBeGreaterThan(lastNoteAt);
    expect(frame[liveAt + 1]).toBe(`globalAlpha = ${velocityAlpha(100) * 0.45}`);
    expect(frame[liveAt + 2]).toMatch(/^fillRect\(288\.5, /);
    expect(frame.indexOf("strokeStyle = playhead")).toBeGreaterThan(liveAt);
  });

  it("shades nothing where the shown track's clips cover the project", () => {
    renderRoll();
    expect(frame).not.toContain("fillStyle = clip-gap");
  });

  it("draws the repeats of the shown track's loops in the note colour, faint, between the notes behind and the notes", () => {
    const repeat: RepeatView = { clipId: 1, trackId: 1, pitch: 60, startTick: 3_840, durationTicks: 960, velocity: 100 };
    const onAnotherTrack: RepeatView = { ...repeat, trackId: 2 };
    const aRepeatsShareOfItsNotesAlpha = 0.3;
    renderRoll({ project: { ...inC, repeats: [repeat, onAnotherTrack] } });
    const repeatAt = frame.indexOf("fillStyle = note");
    expect(frame.slice(repeatAt - 2, repeatAt + 5)).toEqual([
      "strokeStyle = note-behind",
      "lineWidth = 1",
      "fillStyle = note",
      `globalAlpha = ${velocityAlpha(repeat.velocity) * aRepeatsShareOfItsNotesAlpha}`,
      "fillRect(384.5, 221, 95, 18)",
      "globalAlpha = 1",
      "fillStyle = note",
    ]);
    expect(frame.filter((call) => call === "fillRect(384.5, 221, 95, 18)")).toHaveLength(1);
  });

  it("draws a selected note in its own colour", () => {
    const selection: NoteRef[] = [ref(middle)];
    renderRoll({ selection });
    expect(frame).toMatchSnapshot();
  });

  it("draws beat lines only when the grid is coarser than a beat", () => {
    renderRoll({ grid: 1_920, project: { ...inC, key: null } });
    expect(frame).toMatchSnapshot();
  });

  it("draws an open proposal while it is heard: removed notes as ghosts, added notes filled", () => {
    renderRoll({ project: { ...inC, proposal: proposalHearing("proposal") } });
    expect(frame).toMatchSnapshot();
  });

  it("widens its pitches to take in a proposal's notes above and below the ones it shows", () => {
    renderRoll({ project: { ...inC, proposal: proposalAdding([96, 36].map((pitch) => ({ pitch, startTick: 0, durationTicks: 480, velocity: 90, lyric: "" }))) } });
    const labels = frame.filter((call) => call.startsWith("fillText("));
    expect(labels.some((label) => label.startsWith("fillText(C7,"))).toBe(true);
    expect(labels.some((label) => label.startsWith("fillText(C2,"))).toBe(true);
  });

  it("scrolls to a proposal's bars when it opens off screen, keeping the zoom", () => {
    const views: View[] = [];
    renderRoll({
      project: { ...inC, proposal: proposalAdding([{ pitch: 64, startTick: BAR, durationTicks: BAR / 2, velocity: 90, lyric: "" }]) },
      viewRequest: { serial: 1, show: { startTick: 0, endTick: BAR / 2 } },
      onViewChange: (view) => views.push(view),
    });
    expect(views.at(-1)).toEqual({ startTick: BAR, endTick: BAR + BAR / 2 });
  });

  it("draws an open proposal while the original is heard: removed notes ringed, added notes outlined", () => {
    renderRoll({ project: { ...inC, proposal: proposalHearing("original") } });
    expect(frame).toMatchSnapshot();
  });

  it("draws the step grid's pad rows and cells on a drum track", () => {
    renderRoll({ project: beat, pads: PADS, playheadTick: 0 });
    expect(frame).toMatchSnapshot();
  });

  it("draws the step grid with no cells when the steps are too narrow", () => {
    renderRoll({ project: beat, pads: PADS, grid: 30, playheadTick: 0 });
    expect(frame).toMatchSnapshot();
  });

  it("draws a moved note where it would land, its original as a ghost", async () => {
    const canvas = renderRoll();
    await pressAndMove(canvas, { clientX: GUTTER + 200, clientY: 230 }, { clientX: GUTTER + 300, clientY: 190 });
    expect(frame).toMatchSnapshot();
  });

  it("draws a selection being moved together", async () => {
    const canvas = renderRoll({ selection: [ref(low), ref(middle)] });
    await pressAndMove(canvas, { clientX: GUTTER + 200, clientY: 230 }, { clientX: GUTTER + 104, clientY: 250 });
    expect(frame).toMatchSnapshot();
  });

  it("draws a resized note at its new length", async () => {
    const canvas = renderRoll();
    await pressAndMove(canvas, { clientX: GUTTER + 239, clientY: 230 }, { clientX: GUTTER + 300, clientY: 230 });
    expect(frame).toMatchSnapshot();
  });

  it("draws the box being dragged out", async () => {
    const canvas = renderRoll();
    await pressAndMove(canvas, { clientX: GUTTER + 700, clientY: 400 }, { clientX: GUTTER + 600, clientY: 300 });
    expect(frame).toMatchSnapshot();
  });

  it("draws the note the pencil is drawing, from the cell pressed to the grid line nearest the pointer", async () => {
    const canvas = renderRoll({ pencil: true });
    await pressAndMove(canvas, { clientX: GUTTER + 250, clientY: 230 }, { clientX: GUTTER + 310, clientY: 150 });
    expect(frame.slice(-11, -8)).toEqual(["globalAlpha = 0.9043307086614174", "fillStyle = note-selected", "fillRect(240.5, 221, 71, 18)"]);
    expect(frame).toMatchSnapshot();
  });

  it("names the row under the pointer in the full text colour, over the grid or the keyboard, until the pointer leaves", () => {
    const canvas = renderRoll();
    const d4 = { clientX: GUTTER + 300, clientY: 190 };
    const named = () => frame.slice(frame.indexOf("fillStyle = text") + 1).find((call) => call.startsWith("fillText"));

    expect(frame).not.toContain("fillStyle = text");
    fireEvent.mouseMove(canvas, d4);
    expect(named()).toBe("fillText(D4, 16, 190)");
    fireEvent.mouseMove(canvas, { clientX: 4, clientY: 210 });
    expect(named()).toBe("fillText(C#4, 16, 210)");
    fireEvent.mouseLeave(canvas);
    expect(frame).not.toContain("fillStyle = text");
  });

  it("keeps a drum track's pad names and draws no keyboard, wherever the pointer is", () => {
    const canvas = renderRoll({ project: beat, pads: PADS, playheadTick: 0 });
    const before = [...frame];
    fireEvent.mouseMove(canvas, { clientX: PAD_GUTTER + 10, clientY: 450 });
    expect(frame).toEqual(before);
    expect(frame.some((call) => call.includes("keyboard"))).toBe(false);
  });

  it("draws a hit being moved on the step grid", async () => {
    const canvas = renderRoll({ project: beat, pads: PADS, playheadTick: 0 });
    await pressAndMove(canvas, { clientX: PAD_GUTTER + 10, clientY: 450 }, { clientX: PAD_GUTTER + 60, clientY: 390 });
    expect(frame).toMatchSnapshot();
  });
});
