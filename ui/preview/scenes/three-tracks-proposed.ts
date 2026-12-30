import type { ToolCall } from "../../model/provider";
import { asks, says } from "../../testing/scriptedProvider";
import { BAR, BASS, MELODY, song, sceneOf } from "../sceneParts";

const ASKED = "Fill out bars 1 and 2 on the bass, the keys and the pad.";
const SAID = "I wrote bars 1 and 2 on the bass, the keys and the pad. Have a listen.";

const writeOn = (track: string, summary: string): ToolCall => ({
  id: `preview-write-${track}`,
  name: "write_notes",
  input: { track, start_bar: 1, end_bar: 2, notes: "1.1.000 A3 1/4 v100", variation: "", extend: false, summary },
});

export const shows = "A song with Claude's proposal open on three tracks (Bass, Keys and Pad), one row each on its card.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS), {
    scripts: [asks(writeOn("Bass", "A walking line under the chords."), writeOn("Keys", "Chords on the off-beats."), writeOn("Pad", "A held pad.")), says(SAID)],
    proposal: { range: { startTick: 0, endTick: 2 * BAR }, removed: [], added: MELODY.slice(0, 8) },
    opening: { type: "ask", question: ASKED, shows: SAID },
  });
