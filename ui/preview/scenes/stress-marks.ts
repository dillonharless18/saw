import type { ToolCall } from "../../model/provider";
import { asks, says } from "../../testing/scriptedProvider";
import type { Asked } from "../scenes";
import { HOOK_TRACK, HOOK_WORDS, SUNG_HOOK, song, sceneOf } from "../sceneParts";
import type { ProjectView } from "../../bridge";

const IS_SUNG_ON = 307;
const WORDS_MARKED: Pick<ProjectView, "stressOverrides" | "syllableSplits" | "wordWays" | "placeStresses"> = {
  stressOverrides: { en: { the: "1", tonight: "01" } },
  syllableSplits: { en: { tonight: "to-night", fire: "fi-re" } },
  wordWays: { en: { either: "AY1 DH ER0" } },
  placeStresses: [{ trackId: HOOK_TRACK, clipId: HOOK_TRACK, noteId: IS_SUNG_ON, language: "en", word: "is", stresses: "1" }],
};

export const shows =
  "The `lyrics` scene after Claude checked the hook's stress, with Lyrics open in the chat: the roll's marks over each sung syllable, \"the\" marked strong for the whole song and \"is\" marked strong at bar 7 beat 1 only (framed). Your stress marks lists five words, \"either\" said a way chosen (EYE-ther), \"fire\" with typed syllables and no mark, \"is\" with its one place, \"the\" marked strong, and \"tonight\" with both. \"either\" and \"the\" each have a Said menu of the ways CMUdict knows.";

const HOOK_CHECKED_SAID = "Checked the hook's words: the marks over its notes show each syllable's stress.";

const checkHookStress: ToolCall = {
  id: "preview-check-stress",
  name: "check_lyric_stress",
  input: { track: "Vox Hook", start_bar: 0, end_bar: 0, language: "en", words: HOOK_WORDS.join(" ") },
};

const HOOK_STRESS_ASKED: Asked = { question: "check the stress of the hook's words", shows: HOOK_CHECKED_SAID };

export const scene = (name: string) =>
  sceneOf(name, song(HOOK_TRACK, { notes: SUNG_HOOK, ...WORDS_MARKED }), {
    scripts: [asks(checkHookStress), says(HOOK_CHECKED_SAID)],
    opening: { type: "lyricsList", asked: HOOK_STRESS_ASKED },
  });
