import type { ProjectLens } from "../bridge";
import type { LensRules, RuleId } from "./counterpoint/rules";
import type { ModelMessage } from "./provider";
import type { ChatToolName } from "./tools";

export const PART_KINDS = [
  { id: "harmony", name: "Harmony" },
  { id: "melody", name: "Melody" },
  { id: "groove", name: "Groove & drums" },
  { id: "bass", name: "Bass" },
  { id: "form", name: "Form & arrangement" },
  { id: "sound", name: "Sound & mix" },
  { id: "words", name: "Words" },
] as const;

export type PartKind = (typeof PART_KINDS)[number]["id"];

interface PartOf<Kind extends PartKind> {
  kind: Kind;
  text: string;
  leansOn: readonly ChatToolName[];
}

export interface HarmonyChecks {
  voiceLeading: LensRules;
  offersSchemata: boolean;
}

export type HarmonyPart = PartOf<"harmony"> & HarmonyChecks;

export type LensPart = HarmonyPart | PartOf<Exclude<PartKind, "harmony">>;

export interface Lens {
  id: string;
  name: string;
  parts: readonly LensPart[];
  card: string;
  leansOn: readonly ChatToolName[];
}

export const NO_LENS = null;

export type PickedLens = Lens | typeof NO_LENS;

const CHARACTERS_A_TOKEN = 4;

const kindOrder = (kind: PartKind): number => PART_KINDS.findIndex((each) => each.id === kind);

const kindName = (kind: PartKind): string => PART_KINDS[kindOrder(kind)].name;

export const sourcesHeading = (part: LensPart): string => `### ${kindName(part.kind)}`;

const part = (kind: Exclude<PartKind, "harmony">, leansOn: readonly ChatToolName[], text: string): LensPart => ({ kind, text, leansOn });

const harmony = (checks: HarmonyChecks, leansOn: readonly ChatToolName[], text: string): HarmonyPart => ({ kind: "harmony", text, leansOn, ...checks });

function lensOfParts(id: string, name: string, unordered: readonly LensPart[]): Lens {
  const parts = [...unordered].sort((a, b) => kindOrder(a.kind) - kindOrder(b.kind));
  return {
    id,
    name,
    parts,
    card: parts.map((each) => each.text).join(" "),
    leansOn: [...new Set(parts.flatMap((each) => each.leansOn))],
  };
}

export const harmonyOf = (lens: Lens): HarmonyPart | undefined => lens.parts.find((each): each is HarmonyPart => each.kind === "harmony");

const PARALLELS: readonly RuleId[] = ["parallel_fifths", "parallel_octaves", "hidden_fifths", "hidden_octaves"];

const LOOSE: LensRules = { ruleSet: "loose", setsAside: [], alsoChecks: {} };
const LOOSE_PARALLELS_FINE: LensRules = { ruleSet: "loose", setsAside: PARALLELS, alsoChecks: {} };
const COMMON_PRACTICE_PARALLELS_FINE: LensRules = { ruleSet: "common_practice", setsAside: [...PARALLELS, "leading_tone"], alsoChecks: {} };
const COMMON_PRACTICE_IN_RANGE: LensRules = { ruleSet: "common_practice", setsAside: [], alsoChecks: { out_of_range: "every" } };

export const LENSES: readonly Lens[] = [
  lensOfParts("jazz", "Jazz", [
    harmony({ voiceLeading: COMMON_PRACTICE_PARALLELS_FINE, offersSchemata: false }, ["voice_chords", "suggest_substitutions", "rewrite_chords"],
      "Harmony is built on seventh chords and their extensions (9ths, 11ths, 13ths); a major triad usually takes " +
      "its 6th or major 7th. Progressions move by fifths, above all ii–V–I in major and minor, and a tune visits " +
      "other keys briefly through ii–Vs of their own. Voices move by guide tones: each chord's 3rd and 7th step or " +
      "hold into the next chord's, and voicings may leave the root to the bass. Substitutes are welcome: a tritone " +
      "substitute for a dominant, altered tensions (b9, #9, b13) and #11 on a dominant that resolves, a ii placed " +
      "before a V. Parallel voices are no fault here."),
    part("melody", [],
      "Comping puts chords off the beat and leaves room for the melody, and a melody lands chord tones on strong " +
      "beats, reaching them through enclosures and chromatic passing notes."),
    part("groove", [],
      "Eighth notes swing unless the user says straight."),
    part("bass", [],
      "A walking bass plays quarter notes, chord tones on the strong beats and a half-step approach into each new " +
      "chord."),
  ]),
  lensOfParts("classical", "Classical", [
    harmony({ voiceLeading: COMMON_PRACTICE_IN_RANGE, offersSchemata: true }, ["voice_chords", "check_voice_leading", "find_schemata", "insert_schema"],
      "Write as common-practice harmony does, in four parts (soprano, alto, tenor, bass), each in its own range, " +
      "with no more than an octave between neighbouring upper voices. Avoid parallel fifths and octaves between any " +
      "two voices, and hidden ones into the outer voices when the top voice leaps. The leading tone rises to the " +
      "tonic, a chord's seventh falls by step, and a dissonance is prepared and resolved. Prefer contrary motion " +
      "between bass and melody, and inner voices that step and hold common tones. Phrases end in cadences: " +
      "authentic for a full stop, half for a comma, deceptive to carry on. Progressions reach the dominant through " +
      "a predominant (ii or IV). Modulate to closely related keys through a pivot chord. The stock phrase patterns " +
      "of the galant style (a set bass line with its usual upper voices) are good building blocks."),
    part("melody", [],
      "A melody moves mostly by step, follows a leap with a step the other way, and climbs to one high point."),
  ]),
  lensOfParts("pop", "Pop", [
    harmony({ voiceLeading: LOOSE, offersSchemata: true }, [],
      "Harmony can be a loop of four diatonic chords, as the interest is in the melody and rhythm."),
    part("melody", [],
      "The chorus sits higher than the verse, with longer notes and more repetition. A hook is short, repeated and " +
      "easy to sing, and the title falls on its strongest note. A verse melody keeps to a small range; the chorus " +
      "holds the peak; phrases leave space between them."),
    part("form", [],
      "A song is sections that contrast: a verse that tells, a pre-chorus that lifts, and a chorus that lands the " +
      "title and repeats it. The arrangement adds and takes away parts so each chorus is the biggest moment, often " +
      "with a breakdown before the last one."),
    part("sound", ["check_mix"],
      "In the mix the vocal sits on top and clear, and the whole is loud and even, as streaming expects."),
    part("words", ["check_lyric_stress"],
      "Words should sound spoken when sung: stressed syllables on strong beats and long notes, weak ones on short " +
      "notes off the beat. Rhyme at line ends, and give each section's lines a rhythm of their own."),
  ]),
  lensOfParts("rock", "Rock", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Riffs and power chords drive it: root and fifth, often with the octave, so parallel fifths are the sound " +
      "itself, never a fault. Progressions borrow from the minor and mixolydian side of a major key (bVII, bVI, " +
      "bIII) and from the blues."),
    part("melody", [],
      "Melodies and leads use the minor pentatonic and blue notes over major chords."),
    part("groove", ["transform_notes"],
      "Drums and bass stay tight to the grid while vocals and leads may push and pull."),
    part("bass", [],
      "The bass locks to the kick drum, mostly roots in eighth notes, and the drums keep a backbeat on 2 and 4."),
    part("form", [],
      "Guitars double a riff an octave apart, or play it with the bass in unison. Sections are marked by dynamics: " +
      "quieter verses, full choruses, a bridge or solo for contrast."),
    part("sound", ["check_mix"],
      "In the mix the guitars go wide, kick and bass stay centred with room for each, and the vocal stays forward."),
  ]),
  lensOfParts("country", "Country", [
    harmony({ voiceLeading: LOOSE, offersSchemata: false }, ["chart_in_numbers", "write_from_numbers"],
      "Harmony is diatonic and simple (I, IV, V, vi and ii), with a secondary dominant (II7 going to V) for colour. " +
      "Think and talk in Nashville numbers, so a chart moves to any key the singer needs."),
    part("melody", [],
      "Verse melodies sit in the voice's speaking range and the chorus climbs."),
    part("groove", [],
      "The feel is a train beat, a shuffle, a two-step or a straight ballad."),
    part("bass", [],
      "The bass plays root and fifth on alternate beats, walking up or down into chord changes."),
    part("form", [],
      "Fills from fiddle, steel or guitar answer the vocal between its lines, never over them."),
    part("words", ["check_lyric_stress"],
      "A song tells a story in plain, specific words, turns it in the chorus, and makes the title the hook. Each " +
      "stressed syllable falls on a strong beat, so the words read as speech."),
  ]),
  lensOfParts("electronic", "Electronic", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Change comes from adding and taking away parts, filters and automation more than from new chords, and a " +
      "progression of two to four chords may loop for a whole section."),
    part("melody", [],
      "Hooks are short repeated motifs or sounds."),
    part("groove", [],
      "The kick sets the grid (four on the floor for house and techno), and the bass is placed around the kick so " +
      "they don't sound together in the low end."),
    part("form", ["copy_bars"],
      "Music is built from loops and sections of 8, 16 or 32 bars, and the arrangement shapes the energy: build, " +
      "drop, breakdown, build again. Tension rises into a drop with risers, snare rolls and opening filters, and " +
      "the bar before a drop often empties."),
    part("sound", ["check_mix"],
      "Give each part its own range of frequencies. The mix is loud and steady, with the kick and bass kept clear " +
      "of each other."),
  ]),
  lensOfParts("hip-hop", "Hip-hop", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Boom bap records loop a sample over the drums with a simple, round bass: write such a loop as notes."),
    part("groove", ["write_pattern", "transform_notes"],
      "Two ways of working, boom bap and trap: tell them by tempo, or ask. Boom bap is slow, commonly 85–95 bpm: " +
      "the kick lands hard on the beat, the snare on 2 and 4, the hats keep time. Its nod comes from swing, modest " +
      "on kick and snare and stronger on the hats, from velocity (soft hits between the loud ones), and from hits " +
      "nudged off the grid by hand; a clap just ahead of the snare or just behind it is a choice. Trap runs at " +
      "about 140–160 bpm in half time, the snare on beat 3 of each bar, with claps on 2 and 4 if the faster pulse " +
      "should show. The same groove written at half the tempo, snare on 2 and 4, is a choice too. Hats run in 8ths " +
      "and change speed into 16th and 32nd rolls and triplets, often at a bar's end, sometimes several times within " +
      "one."),
    part("bass", ["change_track"],
      "In trap, the 808 is kick and bass in one, a long low note on the root (the sub bass sound suits it), or a " +
      "deep boom with a bassline an octave above; the sub is often kept centred and dry. On a track that plays one " +
      "note at a time, two overlapping notes glide; a glide into a phrase's last note builds tension."),
    part("form", [],
      "In trap, dropping the drums at a section's start and bringing them in on beat 3 makes an edit. Trap is " +
      "sparse: few parts, with a dark synth line or a dramatic brass part on top."),
  ]),
  lensOfParts("rnb-gospel", "R&B & Gospel", [
    harmony({ voiceLeading: COMMON_PRACTICE_PARALLELS_FINE, offersSchemata: false }, ["voice_chords", "rewrite_chords"],
      "Harmony is seventh chords and their extensions: a major 7th takes its 9th and 13th, a minor 7th its 9th and " +
      "11th, and a dominant its 9th or an altered 5th or 9th. A minor 11th can stand in for any minor chord, and a " +
      "voicing may leave out the 3rd or 5th to make room. Holding one top note across chords, borrowed ones too, is " +
      "common. Roots may also move by thirds to chords outside the key. Gospel ends a form with the turnaround " +
      "iii–vi–ii–V into I, and may turn some of its minor chords into dominants. Passing chords are brief: a chord " +
      "a half step above or below the next, on the beat before it, often a dominant 7th; a diminished 7th on the " +
      "raised 4th leading to I over its 5th; a chain of dominant 7ths walking up by half steps into IV is common " +
      "too."),
    part("groove", ["transform_notes"],
      "Drum-machine grooves run about 95–115 bpm, their 16ths straight or swung up to about 70 %, the clap on 2 and " +
      "4 or, in half time, on beat 3; slower grooves take a busier, syncopated kick, and the snare may add soft " +
      "hits between the backbeats. Ballads are slow, a hair behind the beat, often felt in 6/8 or 3/4, and build " +
      "from sparse to full."),
    part("form", [],
      "A phrase is often a call and a shorter answer, between the lead and a group or an instrument, and a repeated " +
      "vamp may lift up a key, a minor third or a whole step, to build."),
    part("sound", [],
      "The keyboard is an electric piano; in gospel, the organ."),
  ]),
  lensOfParts("latin", "Latin", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "In salsa, the piano repeats a syncopated montuno of two to four bars that fits the clave, often in octaves " +
      "over the chord's root, third and fifth, on a loop such as I–IV–V–IV; the electric piano is the nearest sound " +
      "here."),
    part("groove", ["write_pattern"],
      "Two styles, salsa and reggaeton: tell them by the groove, or ask. Salsa rests on clave, a two-bar rhythm of " +
      "five strokes, a three-side and a two-side. Son clave 3–2 strikes 1, the and of 2 and 4, then 2 and 3; 2–3 " +
      "starts on its two-side; rumba clave moves the three-side's last stroke to the and of 4. The three-side's " +
      "3+3+2 is the tresillo. Keep every part in step with one clave through a song, though clave direction is a " +
      "guide, not a rule. Reggaeton runs at about 85–100 bpm, some tracks faster. Its dembow is a kick on every " +
      "beat with the snare three and six 16ths after beats 1 and 3, so each half bar groups 3+3+2; the vocal is " +
      "sung or rapped. Vary the beat with one or two additions, such as a tom fill or a snare fill closing each " +
      "four bars, rather than many."),
    part("bass", [],
      "In salsa, the bass anticipates: it lands on the and of 2 and on 4, held across beat 3 and into the next bar, " +
      "mostly on roots and fifths."),
    part("form", [],
      "In salsa, brass and saxes fill out the band."),
    part("sound", ["change_track"],
      "In salsa, the clave is often only implied by the other parts; the drum kit here has no clave, cowbell or " +
      "timbales, so salsa's clave, cascara and bell parts can't be played as written: say so."),
  ]),
  lensOfParts("metal", "Metal", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, ["write_notes"],
      "Riffs carry it, mostly in natural minor or phrygian, whose flat 2nd over the root is its tension; locrian's " +
      "flat 5th turns up now and then in riffs, but its own chord rarely holds a song. Power chords are root and " +
      "fifth, often with the octave and no third, so parallel fifths are the sound; chromatic passing notes link " +
      "them. A riff keeps returning to a low pedal note between higher notes or chords, tritones and minor 2nds " +
      "among them. Low tunings put the pedal a whole step to a fourth below a guitar's usual lowest note."),
    part("groove", ["write_notes", "transform_notes"],
      "Write muted chugs as short notes on the pedal, with longer accented chords between. A gallop is an 8th and " +
      "two 16ths, or the reverse. Thrash and speed metal drive straight 8ths, often at 175 bpm or more. Death metal " +
      "is chromatic and fast, broken by half-time slams. Black metal repeats each note of arpeggios and runs in " +
      "fast 16ths, left to ring, over blast beats. A blast beat alternates evenly, cymbal and kick together, then " +
      "snare, at about 160–200 bpm. Double kick runs 16ths with bursts of 16th triplets, in flurries with gaps; " +
      "even or varied hits are a choice. Play tight to the grid."),
    part("sound", ["change_track", "check_mix"],
      "The kit here has no ride, crash or china and there is no guitar sound: say so; use hats, and the bass or the " +
      "lead an octave up. In the mix the rhythm parts are doubled and panned hard apart, the bass fills the low " +
      "mids they leave, and the kick has a bright click (higher for fast double kick) and no boost in its deepest " +
      "lows."),
  ]),
];

export const lensOf = (id: ProjectLens): PickedLens => LENSES.find((lens) => lens.id === id) ?? NO_LENS;

export const lensNamed = (id: ProjectLens): string => lensOf(id)?.name ?? "No lens";

const NO_LENS_NAME = "none";

export const lensBlock = ({ name, card, leansOn }: Lens): string =>
  `<lens name="${name}">\nThis project's lens is ${name}, replacing any lens in earlier messages, until a later lens ` +
  `block says otherwise: read the music and suggest changes as this genre's musicians work, where it applies. What ` +
  `the user asks for wins over the lens.\n${card}\nTools this lens leans on: ${leansOn.join(", ")}.\n</lens>`;

export const LENS_SET_ASIDE = `<lens name="${NO_LENS_NAME}">\nThis project has no lens now: set aside any lens in earlier messages.\n</lens>`;

const LENS_NAMED = /<lens name="([^"]+)">/g;

export const textsOf = (history: readonly ModelMessage[]): string[] =>
  history.flatMap((message) => {
    if (message.role === "user") return [message.text];
    return message.role === "toolResults" ? message.results.map((result) => result.content) : [];
  });

const lastLensSaid = (history: readonly ModelMessage[]): string | null =>
  textsOf(history)
    .flatMap((text) => [...text.matchAll(LENS_NAMED)].map((match) => match[1]))
    .at(-1) ?? null;

export function lensToSend(history: readonly ModelMessage[], lens: PickedLens): string {
  const said = lastLensSaid(history);
  if (lens === NO_LENS) return said === null || said === NO_LENS_NAME ? "" : LENS_SET_ASIDE;
  return said === lens.name ? "" : lensBlock(lens);
}

const tokensOf = (text: string): number => Math.ceil(text.length / CHARACTERS_A_TOKEN);

export const partTokens = (lensPart: LensPart): number => tokensOf(lensPart.text);

export const lensTokens = (lens: Lens): number => tokensOf(lensBlock(lens));

export const lensCostWorded = (lens: PickedLens): string | null =>
  lens === NO_LENS ? null : `${lens.name} lens: about ${lensTokens(lens).toLocaleString("en-US")} tokens, sent when picked`;
