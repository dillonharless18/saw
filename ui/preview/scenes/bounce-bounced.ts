import { AUDIO, type TrackView } from "../../bridge";
import { clipOverBars } from "../../testing/fakeBridge";
import { BAR, KEYS, SONG_BARS, SONG_TRACKS, song, sceneOf } from "../sceneParts";

export const shows = "Keys bounced to audio: “Keys (audio)” straight under Keys, with one clip from bar 1, and Keys muted.";

const BOUNCE = 60;

const bounced: TrackView[] = SONG_TRACKS.flatMap((track) =>
  track.id === KEYS
    ? [
        { ...track, muted: true },
        { ...track, id: BOUNCE, name: "Keys (audio)", sound: AUDIO, plugin: null, effects: [], effectsOn: [], clips: [{ ...clipOverBars(BOUNCE, "Keys (audio)", 1, SONG_BARS + 1, BAR), kind: "audio" }] },
      ]
    : [track],
);

const finished = { words: "Bounced “Keys” to the audio track “Keys (audio)” and muted “Keys”. ⌘Z takes it back.", project: song(KEYS, { tracks: bounced }) };

export const scene = (name: string) => sceneOf(name, song(KEYS), { opening: { type: "bounce", track: "Keys", finished } });
