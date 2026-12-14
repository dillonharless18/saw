import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ClipKind, EditorAnswer, ProjectView } from "./bridge";
import { blockNamed, blocksInTheStrip } from "./testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { useFixedRollSize } from "./testing/rollFixture";
import { laneOf, mapBlock, rowOf, songMapShown, theSongMap } from "./testing/songMap";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = emptyProject.ticksPerBar;
const BARS = 8;
const SYNTH = 1;
const BASS = 2;
const PAD = 3;
const VERSE = 11;
const CHORUS = 12;
const BASSLINE = 21;
const SWELL = 31;
const song: ProjectView = {
  ...emptyProject,
  lengthBars: BARS,
  lengthTicks: BARS * BAR,
  cycleRange: { startTick: 2 * BAR, endTick: 6 * BAR },
  cycleOn: true,
  clipsShown: true,
  tracks: [
    track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(CHORUS, "Chorus", 3, 2, BAR)] }),
    track(BASS, "Bass", { clips: [clipOverBars(BASSLINE, "Bassline", 5, 2, BAR)] }),
    track(PAD, "Pad", { folded: true, clips: [clipOverBars(SWELL, "Swell", 1, 8, BAR)] }),
  ],
};

const VOCALS = 4;
const VOX = 41;
const withVocals = (kind: ClipKind): ProjectView => ({
  ...song,
  tracks: [...song.tracks, track(VOCALS, "Vocals", { sound: "audio", clips: [{ ...clipOverBars(VOX, "Vox", 1, 1, BAR), kind }] })],
});

async function renderSong(project: ProjectView = song) {
  const bridge = createFakeBridge(project);
  await renderLoaded(<App bridge={bridge} />);
  return bridge;
}

async function click(element: HTMLElement) {
  await act(async () => {
    fireEvent.click(element);
  });
}

async function answered(asking: Promise<EditorAnswer>): Promise<EditorAnswer> {
  let answer: EditorAnswer | undefined;
  await act(async () => {
    answer = await asking;
  });
  return answer as EditorAnswer;
}

const trackShowing = () => screen.getByRole("navigation", { name: "Tracks" }).querySelector("[aria-current='true'].track")?.textContent;
const selectedInStrip = () =>
  blocksInTheStrip()
    .filter((block) => block.getAttribute("aria-current") === "true")
    .map((block) => block.getAttribute("aria-label"));
const rowNames = () => within(theSongMap()).getAllByRole("list", { name: /: clips$/ }).map((lane) => lane.getAttribute("aria-label"));
const cycleBracket = () => theSongMap().querySelector<HTMLElement>(".song-map-cycle");
const playheadLine = () => theSongMap().querySelector<HTMLElement>(".song-map-playhead");
const theRoll = () => screen.getByRole("list", { name: "Clips" });

describe("the song map", () => {
  it("is not there while Song map is off", async () => {
    await renderSong({ ...song, clipsShown: false });

    expect(songMapShown()).toBe(false);
  });

  it("shows a row for every track, folded ones too, above the piano roll", async () => {
    await renderSong();

    expect(rowNames()).toEqual(["Synth: clips", "Bass: clips", "Pad: clips"]);
    expect(theSongMap().compareDocumentPosition(theRoll()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("draws each clip as a block across its share of the whole song", async () => {
    await renderSong();

    const chorus = mapBlock("Synth", "Chorus").closest("li") as HTMLElement;
    expect(chorus.style.left).toBe("25%");
    expect(chorus.style.width).toBe("25%");
    expect(within(laneOf("Synth")).getAllByRole("button").map((block) => block.getAttribute("aria-label"))).toEqual(["Verse, bars 1 to 2", "Chorus, bars 3 to 4"]);
  });

  it("lights the showing track's row, and moves the light when another track shows", async () => {
    await renderSong();
    expect(rowOf("Synth").getAttribute("aria-current")).toBe("true");
    expect(rowOf("Bass").getAttribute("aria-current")).toBeNull();

    await click(screen.getByRole("button", { name: "Bass" }));

    expect(rowOf("Bass").getAttribute("aria-current")).toBe("true");
    expect(rowOf("Synth").getAttribute("aria-current")).toBeNull();
  });

  it("draws the cycle as a bracket over its bars, lit while cycling", async () => {
    await renderSong();

    const bracket = cycleBracket() as HTMLElement;
    expect(bracket.style.left).toBe("25%");
    expect(bracket.style.width).toBe("50%");
    expect(bracket.getAttribute("aria-label")).toBe("Cycle, bars 3 to 6");
    expect(bracket.classList.contains("is-on")).toBe(true);
  });

  it("draws the cycle dim while cycling is off", async () => {
    await renderSong({ ...song, cycleOn: false });

    expect(cycleBracket()?.classList.contains("is-on")).toBe(false);
  });

  it("draws the playhead where it is in the song", async () => {
    const bridge = await renderSong();

    await act(async () => bridge.emitPlayhead(2 * BAR));

    expect(playheadLine()?.style.left).toBe("25%");
    expect(playheadLine()?.getAttribute("aria-hidden")).toBe("true");
  });

  it("shows another track at the clicked clip's bar, with the clip selected", async () => {
    const bridge = await renderSong();
    await answered(bridge.askEditor({ type: "show", change: { bars: { startBar: 1, endBar: 2 } } }));

    await click(mapBlock("Bass", "Bassline"));

    expect(trackShowing()).toBe("Bass");
    expect(selectedInStrip()).toEqual(["Bassline, bars 5 to 6"]);
    expect(mapBlock("Bass", "Bassline").getAttribute("aria-current")).toBe("true");
    expect(await answered(bridge.askEditor({ type: "seen" }))).toMatchObject({ inView: { startTick: 4 * BAR, endTick: 6 * BAR } });
  });

  it("leaves the view as it is while the piano roll shows the whole song", async () => {
    const bridge = await renderSong();

    await click(mapBlock("Bass", "Bassline"));

    expect(await answered(bridge.askEditor({ type: "seen" }))).toMatchObject({ inView: { startTick: 0, endTick: BARS * BAR } });
  });

  it("keeps the view inside the song for a clip near its end", async () => {
    const OUTRO = 22;
    const bridge = await renderSong({
      ...song,
      tracks: song.tracks.map((each) => (each.id === BASS ? { ...each, clips: [...each.clips, clipOverBars(OUTRO, "Outro", 8, 1, BAR)] } : each)),
    });
    await answered(bridge.askEditor({ type: "show", change: { bars: { startBar: 1, endBar: 4 } } }));

    await click(mapBlock("Bass", "Outro"));

    expect(await answered(bridge.askEditor({ type: "seen" }))).toMatchObject({ inView: { startTick: 4 * BAR, endTick: BARS * BAR } });
  });

  it("selects the clicked clip on the track already showing", async () => {
    await renderSong();

    await click(mapBlock("Synth", "Chorus"));

    expect(trackShowing()).toBe("Synth");
    expect(selectedInStrip()).toEqual(["Chorus, bars 3 to 4"]);
    expect(blockNamed("Verse").getAttribute("aria-current")).toBeNull();
  });

  it("leaves no clips in the track heads", async () => {
    await renderSong();

    expect(within(screen.getByRole("navigation", { name: "Tracks" })).queryAllByRole("list", { name: /: clips$/ })).toEqual([]);
  });

  it("marks an audio clip whose file is missing, in the map and in the strip", async () => {
    await renderSong(withVocals("missingAudio"));
    await click(mapBlock("Vocals", "Vox"));

    for (const block of [mapBlock("Vocals", "Vox"), blockNamed("Vox")]) {
      expect(block.getAttribute("aria-label")).toBe("Vox, bar 1: its audio file is missing");
      expect(block.classList.contains("is-missing")).toBe(true);
      expect(block.getAttribute("title")).toMatch(/^Its audio file is missing or cannot be read, so it is silent\./);
    }
  });

  it("does not mark an audio clip whose file is there", async () => {
    await renderSong(withVocals("audio"));
    await click(mapBlock("Vocals", "Vox"));

    expect(blockNamed("Vox").getAttribute("aria-label")).toBe("Vox, bar 1");
    expect(mapBlock("Vocals", "Vox").classList.contains("is-missing")).toBe(false);
  });
});
