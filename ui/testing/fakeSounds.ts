import type { Sound, SoundSettings, SoundView } from "../bridge";
import SOUND_DEFAULTS from "./soundDefaults.json";

export const defaultsOf = (sound: Sound): SoundSettings | null => (SOUND_DEFAULTS as Record<Sound, SoundSettings | null>)[sound] ?? null;

export const SOUNDS: SoundView[] = [
  { id: "synth", name: "Synth", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("synth") },
  { id: "bass", name: "Bass", kit: false, oneNoteAtATime: true, lowPitch: 28, highPitch: 51, defaults: defaultsOf("bass") },
  { id: "sub-bass", name: "Sub bass", kit: false, oneNoteAtATime: true, lowPitch: 28, highPitch: 51, defaults: defaultsOf("sub-bass") },
  { id: "epiano", name: "Electric piano", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("epiano") },
  { id: "organ", name: "Organ", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("organ") },
  { id: "bell", name: "Bell", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("bell") },
  { id: "warm-pad", name: "Warm pad", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("warm-pad") },
  { id: "strings", name: "Strings", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("strings") },
  { id: "pluck", name: "Pluck", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("pluck") },
  { id: "lead", name: "Lead", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("lead") },
  { id: "brass", name: "Brass", kit: false, oneNoteAtATime: false, lowPitch: 48, highPitch: 71, defaults: defaultsOf("brass") },
  { id: "flute", name: "Flute", kit: false, oneNoteAtATime: false, lowPitch: 60, highPitch: 83, defaults: defaultsOf("flute") },
  { id: "alto-sax", name: "Alto sax", kit: false, oneNoteAtATime: false, lowPitch: 53, highPitch: 76, defaults: defaultsOf("alto-sax") },
  { id: "tenor-sax", name: "Tenor sax", kit: false, oneNoteAtATime: false, lowPitch: 46, highPitch: 69, defaults: defaultsOf("tenor-sax") },
  { id: "baritone-sax", name: "Baritone sax", kit: false, oneNoteAtATime: false, lowPitch: 36, highPitch: 59, defaults: defaultsOf("baritone-sax") },
  { id: "drums", name: "Drums", kit: true, oneNoteAtATime: false, lowPitch: 36, highPitch: 50, defaults: defaultsOf("drums") },
];
