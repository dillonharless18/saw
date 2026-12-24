import { galleryColourTheme } from "../../themes/gallery";
import { DRUMS, EFFECTS_FOUND, HOOK_TRACK, KEYS, MIXED_THROUGH_EFFECTS, PLAYING_LEVELS, PLAYING_MASTER, sceneOf, song } from "../sceneParts";

export const shows =
  "Switches on beside the track you are working on: Keys showing, Drums soloed, Vox Hook muted, Metronome, Snap and Cycle on, Keys' second effect off. Add `&view=mix` for Mix and `&colours=<gallery theme>` for a colour theme; set the browser's colour scheme for dark or light.";

const asked = (key: string) => (typeof window === "undefined" ? null : new URLSearchParams(window.location.search).get(key));

const SWITCHED = MIXED_THROUGH_EFFECTS.map((track) => ({
  ...track,
  soloed: track.id === DRUMS,
  muted: track.id === HOOK_TRACK,
}));

export const scene = (name: string) =>
  sceneOf(
    name,
    song(KEYS, {
      tracks: SWITCHED,
      masterVolume: 85,
      metronomeOn: true,
      recordSnap: true,
      cycleOn: true,
      arrangement: asked("view") === "mix" ? "mix" : "write",
    }),
    {
      plugins: EFFECTS_FOUND,
      opening: { type: "levels", levels: PLAYING_LEVELS, master: PLAYING_MASTER },
      colourTheme: galleryColourTheme(asked("colours") ?? "")?.name ?? "SAW",
    },
  );
