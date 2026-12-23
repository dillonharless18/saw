import type { LensBlend, ProjectLens } from "../bridge";
import { jsonForContext } from "../quotedName";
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

export type Feel = "straight" | "swung";

export const SWUNG_FROM = 58;

export interface BpmRange {
  low: number;
  high: number | null;
}

export interface Beat {
  feel?: Feel;
  tempo?: readonly BpmRange[];
}

interface PartOf<Kind extends PartKind> {
  kind: Kind;
  plain: string;
  text: string;
  leansOn: readonly ChatToolName[];
  beat: Beat;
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
  opening: string;
  parts: readonly LensPart[];
  card: string;
  leansOn: readonly ChatToolName[];
}

export const NO_LENS = null;

export type PickedLens = Lens | typeof NO_LENS;

const CHARACTERS_A_TOKEN = 4;

const kindOrder = (kind: PartKind): number => PART_KINDS.findIndex((each) => each.id === kind);

export const kindName = (kind: PartKind): string => PART_KINDS[kindOrder(kind)].name;

export const sourcesHeading = (part: LensPart): string => `### ${kindName(part.kind)}`;

const part = (kind: Exclude<PartKind, "harmony">, leansOn: readonly ChatToolName[], plain: string, text: string, beat: Beat = {}): LensPart => ({ kind, plain, text, leansOn, beat });

const harmony = (checks: HarmonyChecks, leansOn: readonly ChatToolName[], plain: string, text: string, beat: Beat = {}): HarmonyPart => ({ kind: "harmony", plain, text, leansOn, beat, ...checks });

const inKindOrder = <Item>(items: readonly Item[], kindOf: (item: Item) => PartKind): Item[] => [...items].sort((a, b) => kindOrder(kindOf(a)) - kindOrder(kindOf(b)));

const twoOfAKind = (kinds: readonly PartKind[]): PartKind | undefined => kinds.find((kind, at) => kinds.indexOf(kind) !== at);

interface CardWriting {
  opening: string;
  cardOf(parts: readonly LensPart[]): string;
}

const builtinOpening = (name: string): string =>
  `This project's lens is ${name}, replacing any lens in earlier messages, until a later lens block says otherwise: read ` +
  `the music and suggest changes as this genre's musicians work, where it applies. What the user asks for wins over the lens.`;

const builtinCard = (name: string): CardWriting => ({ opening: builtinOpening(name), cardOf: (parts) => parts.map((each) => each.text).join(" ") });

function lensOfParts(id: string, name: string, unordered: readonly LensPart[], writing: CardWriting = builtinCard(name)): Lens {
  const repeated = twoOfAKind(unordered.map((each) => each.kind));
  if (repeated !== undefined) throw new Error(`A lens has one part of each kind, but ${name} has two ${kindName(repeated)} parts.`);
  const parts = inKindOrder(unordered, (each) => each.kind);
  return {
    id,
    name,
    opening: writing.opening,
    parts,
    card: writing.cardOf(parts),
    leansOn: [...new Set(parts.flatMap((each) => each.leansOn))],
  };
}

export const harmonyOf = (lens: Lens): HarmonyPart | undefined => lens.parts.find((each): each is HarmonyPart => each.kind === "harmony");

const SWUNG: Beat = { feel: "swung" };
const BOOM_BAP_TEMPO: BpmRange = { low: 85, high: 95 };
const TRAP_TEMPO: BpmRange = { low: 140, high: 160 };
const HOUSE_TEMPO: BpmRange = { low: 115, high: 130 };
const DUBSTEP_TEMPO: BpmRange = { low: 135, high: 145 };

const PARALLELS: readonly RuleId[] = ["parallel_fifths", "parallel_octaves", "hidden_fifths", "hidden_octaves"];

const LOOSE: LensRules = { ruleSet: "loose", setsAside: [], alsoChecks: {} };
const LOOSE_PARALLELS_FINE: LensRules = { ruleSet: "loose", setsAside: PARALLELS, alsoChecks: {} };
const COMMON_PRACTICE_PARALLELS_FINE: LensRules = { ruleSet: "common_practice", setsAside: [...PARALLELS, "leading_tone"], alsoChecks: {} };
const COMMON_PRACTICE_IN_RANGE: LensRules = { ruleSet: "common_practice", setsAside: [], alsoChecks: { out_of_range: "every" } };

export const LENSES: readonly Lens[] = [
  lensOfParts("jazz", "Jazz", [
    harmony({ voiceLeading: COMMON_PRACTICE_PARALLELS_FINE, offersSchemata: false }, ["voice_chords", "suggest_substitutions", "rewrite_chords"],
      "Seventh chords and their extensions, ii–V–Is moving by fifths, guide tones leading into each chord, and substitutes such as the tritone substitute.",
      "Harmony is built on seventh chords and their extensions (9ths, 11ths, 13ths); a major triad usually takes " +
      "its 6th or major 7th. Progressions move by fifths, often as ii–V–I in major and minor, and a tune visits " +
      "other keys briefly through ii–Vs of their own. Voices move by guide tones: each chord's 3rd and 7th step or " +
      "hold into the next chord's, and voicings may leave the root to the bass. Substitutes are welcome: a tritone " +
      "substitute for a dominant, altered tensions (b9, #9, b13) on a dominant that resolves, a ii placed " +
      "before a V. Parallel voices are no fault here."),
    part("melody", [],
      "Melodies land chord tones on strong beats, reached through enclosures and chromatic passing notes, and comping sits off the beat.",
      "Comping puts chords off the beat and leaves room for the melody, and a melody lands chord tones on strong " +
      "beats, reaching them through enclosures and chromatic passing notes."),
    part("groove", [],
      "Eighth notes swing unless you ask for straight.",
      "Eighth notes swing unless the user says straight.", SWUNG),
    part("bass", [],
      "The bass walks in quarter notes, chord tones on strong beats, stepping into each new chord by a half step.",
      "A walking bass plays quarter notes, chord tones on the strong beats and a half-step approach into each new " +
      "chord.", SWUNG),
  ]),
  lensOfParts("classical", "Classical", [
    harmony({ voiceLeading: COMMON_PRACTICE_IN_RANGE, offersSchemata: true }, ["voice_chords", "check_voice_leading", "find_schemata", "insert_schema"],
      "Four-part writing by common-practice rules: dissonances prepared and resolved, phrases ending in cadences, and galant phrase patterns on offer.",
      "Write as common-practice harmony does, in four parts (soprano, alto, tenor, bass), each in its own range, " +
      "with no more than an octave between neighbouring upper voices. Avoid parallel fifths and octaves between any " +
      "two voices, and hidden ones into the outer voices when the top voice leaps. The leading tone rises to the " +
      "tonic, a chord's seventh falls by step, and a dissonance is prepared and resolved. Prefer contrary motion " +
      "between bass and melody, and inner voices that step and hold common tones. Phrases end in cadences: " +
      "authentic for a full stop, half for a comma, deceptive to carry on. Progressions reach the dominant through " +
      "a predominant (ii or IV). Modulate to closely related keys through a pivot chord. The stock phrase patterns " +
      "of the galant style (a set bass line with its usual melody) are good building blocks."),
    part("melody", [],
      "Melodies move mostly by step, answer a leap with a step back, and climb to one high point.",
      "A melody moves mostly by step, follows a leap with a step the other way, and climbs to one high point."),
  ]),
  lensOfParts("pop", "Pop", [
    harmony({ voiceLeading: LOOSE, offersSchemata: true }, [],
      "Sections often loop four chords, such as vi–IV–I–V.",
      "Harmony is often a loop of four chords repeated through a section, such as vi–IV–I–V."),
    part("melody", [],
      "Short, repeated hooks that often carry the title, with the chorus higher and in longer notes than the verse.",
      "The chorus sits higher than the verse, with longer notes and more repetition. A hook is short, repeated and " +
      "easy to sing, and often carries the title. A verse melody keeps to a small range; the chorus " +
      "holds the peak; phrases leave space between them."),
    part("form", [],
      "Verse, pre-chorus and chorus that contrast, with parts added so the last chorus is the biggest.",
      "A song is sections that contrast: a verse that tells, a pre-chorus that lifts, and a chorus that lands the " +
      "title and repeats it. The arrangement adds parts as the song goes on, so the last chorus is the biggest moment, " +
      "often after a stripped-back section."),
    part("sound", ["check_mix"],
      "Mix advice keeps the vocal centred and clear, and keeps dynamics rather than chasing loudness.",
      "In the mix the vocal sits centred, forward and clear. Streaming services turn loud masters down to one " +
      "level, so don't trade dynamics for loudness."),
    part("words", ["check_lyric_stress"],
      "Lyrics with stressed syllables on strong beats and rhymes at line ends.",
      "Words should sound spoken when sung: stressed syllables on strong beats, weak ones off them. " +
      "Rhyme at line ends, and give each section's lines a rhythm of their own."),
  ]),
  lensOfParts("rock", "Rock", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Riffs and power chords, with bVII, bVI and bIII borrowed from the minor and mixolydian side of the key, and from the blues.",
      "Riffs and power chords drive rock: root and fifth, often with the octave, so parallel fifths are the sound " +
      "itself, never a fault. Progressions borrow from the minor and mixolydian side of a major key (bVII, bVI, " +
      "bIII) and from the blues."),
    part("melody", [],
      "Lines and leads from the minor pentatonic, with blue notes over major chords.",
      "Melodies and leads use the minor pentatonic and blue notes over major chords."),
    part("groove", ["transform_notes"],
      "Drums keep a steady pulse, with the bass or vocal free to sit a touch ahead or behind.",
      "The drums keep a steady pulse; the bass or a vocal may sit a touch ahead of or behind it, by choice."),
    part("bass", [],
      "The bass locks to the kick, mostly roots in 8ths, under a backbeat on 2 and 4.",
      "The bass locks to the kick drum, mostly roots in eighth notes, and the drums keep a backbeat on 2 and 4."),
    part("form", [],
      "Riffs doubled at the octave or with the bass; quieter verses, then full choruses and solos.",
      "Guitars double a riff an octave apart, or play it with the bass in unison. Sections are marked by dynamics: " +
      "quieter verses, then full choruses and solos."),
    part("sound", ["check_mix"],
      "Mix advice spreads the guitars wide, keeps kick and bass centred with room for each, and keeps the vocal forward.",
      "In the mix the guitars go wide, kick and bass stay centred with room for each, and the vocal stays forward."),
  ]),
  lensOfParts("country", "Country", [
    harmony({ voiceLeading: LOOSE, offersSchemata: false }, ["chart_in_numbers", "write_from_numbers"],
      "Simple diatonic chords with a major II, talked about in Nashville numbers so a chart moves to any key.",
      "Harmony is diatonic and simple (I, IV, V, vi and ii), with the II made major, often II7, going to V for colour. " +
      "Think and talk in Nashville numbers, so a chart moves to any key the singer needs."),
    part("melody", [],
      "Verses in a speaking range, choruses that climb.",
      "Verse melodies sit in the voice's speaking range and the chorus climbs."),
    part("groove", [],
      "A train beat, two-beat, shuffle, waltz or ballad feel.",
      "The feel is a train beat, a two-beat, a shuffle, a waltz or a ballad."),
    part("bass", [],
      "The bass alternates root and fifth and walks into chord changes.",
      "The bass plays root and fifth on alternate beats, walking up or down into chord changes."),
    part("form", [],
      "Fiddle, steel or guitar fills answer the vocal between its lines.",
      "Fills from fiddle, steel or guitar answer the vocal between its lines, never over them."),
    part("words", ["check_lyric_stress"],
      "A plain, specific story, the title as the chorus's hook, and stressed syllables on strong beats.",
      "A song tells a story in plain, specific words: the verses move it on, and the chorus sums it up around " +
      "the title, its hook. Each stressed syllable falls on a strong beat, so the words read as speech."),
  ]),
  lensOfParts("electronic", "Electronic", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Loops of two to four chords, with change coming from parts, filters and automation more than new chords.",
      "Change comes from adding and taking away parts, filters and automation more than from new chords, and a " +
      "progression of two to four chords may loop for a whole section."),
    part("melody", [],
      "Hooks as short repeated motifs or sounds.",
      "Hooks are short repeated motifs or sounds."),
    part("groove", [],
      "The kick sets the grid, four on the floor for house and techno, with the bass placed around it.",
      "The kick sets the grid (four on the floor for house and techno), and the bass is placed around the kick so " +
      "they don't sound together in the low end."),
    part("form", ["copy_bars"],
      "Sections of 8, 16 or 32 bars shaped into builds, drops and breakdowns, with risers and an emptied bar before a drop.",
      "Music is built from loops and sections of 8, 16 or 32 bars, and the arrangement shapes the energy: build, " +
      "drop, breakdown, build again. Tension rises into a drop with risers, snare rolls and opening filters, and " +
      "the bar before a drop often empties."),
    part("sound", ["check_mix"],
      "Mix advice gives each part its own frequencies and keeps kick and bass apart.",
      "Give each part its own range of frequencies, and keep the kick and bass clear of each other."),
  ]),
  lensOfParts("hip-hop", "Hip-hop", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Boom bap's looped sample, written as notes over a simple bass.",
      "Boom bap records loop a sample over the drums with a simple, round bass: write such a loop as notes.", { tempo: [BOOM_BAP_TEMPO] }),
    part("groove", ["write_pattern", "transform_notes"],
      "Boom bap at about 85–95 bpm with swing and soft hits, or trap at about 140–160 bpm in half time with hat rolls.",
      "Two ways of working, boom bap and trap: tell them by tempo, or ask. Boom bap is slow, commonly 85–95 bpm: " +
      "the kick lands hard on the beat, the snare on 2 and 4, the hats keep time. Its nod comes from swing, modest " +
      "on kick and snare and stronger on the hats, from velocity (soft hits between the loud ones), and from hits " +
      "nudged off the grid by hand; a clap just ahead of the snare or just behind it is a choice. Trap runs at " +
      "about 140–160 bpm in half time, the snare on beat 3 of each bar, with claps on 2 and 4 if the faster pulse " +
      "should show. The same groove written at half the tempo, snare on 2 and 4, is a choice too. Hats run in 8ths " +
      "and change speed into 16th and 32nd rolls and triplets, often at a bar's end, sometimes several times within " +
      "one.", { tempo: [BOOM_BAP_TEMPO, TRAP_TEMPO] }),
    part("bass", ["change_track"],
      "In trap, an 808 as kick and bass in one, with glides between overlapping notes.",
      "In trap, the 808 is kick and bass in one, a long low note on the root (the sub bass sound suits it), or a " +
      "deep boom with a bassline an octave above; the sub is often kept centred and dry. On a track that plays one " +
      "note at a time, two overlapping notes glide; a glide into a phrase's last note builds tension.", { tempo: [TRAP_TEMPO] }),
    part("form", [],
      "In trap, few parts, and drums dropped at a section's start and brought back on beat 3.",
      "In trap, dropping the drums at a section's start and bringing them in on beat 3 makes an edit. Trap is " +
      "sparse: few parts, with a dark synth line or a dramatic brass part on top.", { tempo: [TRAP_TEMPO] }),
  ]),
  lensOfParts("rnb-gospel", "R&B & Gospel", [
    harmony({ voiceLeading: COMMON_PRACTICE_PARALLELS_FINE, offersSchemata: false }, ["voice_chords", "rewrite_chords"],
      "Extended seventh chords, minor 11ths, a held top note, gospel turnarounds and brief passing chords.",
      "Harmony is seventh chords and their extensions: a major 7th takes its 9th and 13th, a minor 7th its 9th and " +
      "11th, and a dominant its 9th or an altered 5th or 9th. A minor 11th can stand in for any minor chord, and a " +
      "voicing may leave out the 3rd or 5th to make room. Holding one top note across chords, borrowed ones too, is " +
      "common. Roots may also move by thirds to chords outside the key. Gospel ends a form with the turnaround " +
      "iii–vi–ii–V into I, and may turn some of its minor chords into dominants. Passing chords are brief: a chord " +
      "a half step above or below the next, on the beat before it, often a dominant 7th; a diminished 7th on the " +
      "raised 4th leading to I over its 5th; a chain of dominant 7ths walking up by half steps into IV is common " +
      "too."),
    part("groove", ["transform_notes"],
      "Drum-machine grooves at about 95–115 bpm with straight or swung 16ths, or slow ballads that build.",
      "Drum-machine grooves run about 95–115 bpm, their 16ths straight or swung up to about 70 %, the clap on 2 and " +
      "4 or, in half time, on beat 3; slower grooves take a busier, syncopated kick, and the snare may add soft " +
      "hits between the backbeats. Ballads are slow, a hair behind the beat, often felt in 6/8 or 3/4, and build " +
      "from sparse to full."),
    part("form", [],
      "Calls and shorter answers, and vamps that lift up a key.",
      "A phrase is often a call and a shorter answer, between the lead and a group or an instrument, and a repeated " +
      "vamp may lift up a key, a minor third or a whole step, to build."),
    part("sound", [],
      "Electric piano for the keys; organ in gospel.",
      "The keyboard is an electric piano; in gospel, the organ."),
  ]),
  lensOfParts("latin", "Latin", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "In salsa, a looped piano montuno that fits the clave.",
      "In salsa, the piano repeats a syncopated montuno of two to four bars that fits the clave, often in octaves " +
      "over the chord's root, third and fifth, on a loop such as I–IV–V–IV; the electric piano is the nearest sound " +
      "here."),
    part("groove", ["write_pattern"],
      "Salsa's parts kept in step with one clave, or reggaeton's dembow at about 85–100 bpm.",
      "Two styles, salsa and reggaeton: tell them by the groove, or ask. Salsa rests on clave, a two-bar rhythm of " +
      "five strokes, a three-side and a two-side. Son clave 3–2 strikes 1, the and of 2 and 4, then 2 and 3; 2–3 " +
      "starts on its two-side; rumba clave moves the three-side's last stroke to the and of 4. The three-side's " +
      "3+3+2 is the tresillo. Keep every part in step with one clave through a song, though clave direction is a " +
      "guide, not a rule. Reggaeton runs at about 85–100 bpm, some tracks faster. Its dembow is a kick on every " +
      "beat with the snare three and six 16ths after beats 1 and 3, so each half bar groups 3+3+2; the vocal is " +
      "sung or rapped. Vary the beat with one or two additions, such as a tom fill or a snare fill closing each " +
      "four bars, rather than many."),
    part("bass", [],
      "In salsa, the bass anticipates, landing on the and of 2 and on 4.",
      "In salsa, the bass anticipates: it lands on the and of 2 and on 4, held across beat 3 and into the next bar, " +
      "mostly on roots and fifths."),
    part("form", [],
      "In salsa, brass and saxes round out the band.",
      "In salsa, brass and saxes fill out the band."),
    part("sound", ["change_track"],
      "Claude says so when salsa's clave, cascara or bell parts can't be played, as SAW's kit has no clave, cowbell or timbales.",
      "In salsa, the clave is often only implied by the other parts; the drum kit here has no clave, cowbell or " +
      "timbales, so salsa's clave, cascara and bell parts can't be played as written: say so."),
  ]),
  lensOfParts("metal", "Metal", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, ["write_notes"],
      "Riffs in natural minor or phrygian around a low pedal, with power chords linked by chromatic passing notes.",
      "Riffs carry metal, mostly in natural minor or phrygian, whose flat 2nd over the root is its tension; locrian's " +
      "flat 5th turns up now and then in riffs, but its own chord rarely holds a song. Power chords are root and " +
      "fifth, often with the octave and no third, so parallel fifths are the sound; chromatic passing notes link " +
      "them. A riff keeps returning to a low pedal note between higher notes or chords, tritones and minor 2nds " +
      "among them. Low tunings put the pedal a whole step to a fourth below a guitar's usual lowest note."),
    part("groove", ["write_notes", "transform_notes"],
      "Chugs, gallops, double kick and blast beats, fast (thrash at 175 bpm or more) and tight to the grid.",
      "Write muted chugs as short notes on a low pedal, with longer accented chords between. A gallop is an 8th and " +
      "two 16ths, or the reverse. Thrash and speed metal drive straight 8ths, often at 175 bpm or more. Death metal " +
      "is chromatic and fast, broken by half-time slams. Black metal repeats each note of arpeggios and runs in " +
      "fast 16ths, left to ring, over blast beats. A blast beat alternates evenly, cymbal and kick together, then " +
      "snare, at about 160–200 bpm. Double kick runs 16ths with bursts of 16th triplets, in flurries with gaps; " +
      "even or varied hits are a choice. Play tight to the grid.", { feel: "straight" }),
    part("sound", ["change_track", "check_mix"],
      "Claude says SAW has no ride, crash or guitar sound; mix advice doubles the rhythm parts and pans them hard apart.",
      "The kit here has no ride, crash or china and there is no guitar sound: say so; use hats, and the bass or the " +
      "lead an octave up. In the mix the rhythm parts are doubled and panned hard apart, the bass fills the low " +
      "mids they leave, and the kick has a bright click (higher for fast double kick) and no boost in its deepest " +
      "lows."),
  ]),
  lensOfParts("blues", "Blues", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, ["write_from_numbers"],
      "The 12-bar form in dominant 7ths, with the quick change, a turnaround into V, minor blues and 8- and 16-bar forms.",
      "The 12-bar blues is three 4-bar phrases, I I I I, IV IV I I, V IV I I, every chord a dominant 7th, as colour; " +
      "phrases close IV to I more than V to I. IV in bar 2 (the quick change) is common, not universal. " +
      "Bars 11–12 turn around to V: V alone, or I VI ii V; a 7#9 on V adds tension. Minor blues makes i and iv minor " +
      "7ths, V stays dominant, and its last phrase runs ii–V–i or bVI7–V7–i, a choice. 8- and 16-bar forms exist too."),
    part("melody", [],
      "Blue notes (flat 3rd, 5th and 7th) are welcome over major chords, and Claude names them as outside the key rather than wrong.",
      "Blue notes belong here, outside the key: b3, b5 and b7 over major chords, the b3 often rising to the 3rd; say " +
      "they're outside it, never call them wrong. Melody draws on the blues scale (1 b3 4 b5 5 b7) or the major blues " +
      "scale (1 2 b3 3 5 6)."),
    part("groove", ["write_notes", "transform_notes"],
      "A shuffle: long-short 8ths on the hats, snare on 2 and 4 or on 3, chords rocking 5th to 6th, written as notes and swung.",
      "The shuffle is the feel: 8ths long-short, a triplet with its middle note left out, so swing them to about 67. Hats " +
      "play it, the snare lands on 2 and 4 (on 3 for a half-time shuffle), and chords may rock from root and 5th to root " +
      "and 6th. Write it as notes, then swing it.", SWUNG),
    part("bass", ["write_notes"],
      "The bass walks quarter notes through the chords or doubles the riff and the kick.",
      "The bass walks quarter notes through the chord tones, or doubles the riff and the kick; a line from " +
      "the minor pentatonic, with no 3rd, fits major or minor blues."),
    part("form", [],
      "Call and response: the voice sings half of each phrase and an instrument answers.",
      "Call and response: the voice sings in a phrase's first two bars, an instrument answers in the other " +
      "two."),
    part("sound", ["change_track"],
      "Claude says SAW has no guitar or ride cymbal sound, and uses the electric piano or the lead instead.",
      "There is no guitar or ride cymbal sound here: say so, and use the electric piano or the lead."),
    part("words", [],
      "Verses of three lines: a line, the line again, then a line that answers it.",
      "A verse is three lines, one to a phrase: a line, the line again (perhaps changed), then a line answering it."),
  ]),
  lensOfParts("house", "House", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, ["voice_chords"],
      "Looped 7th chords, often with a 9th or 11th, played as short syncopated stabs that leave the root to the bass.",
      "Chords are minor or major 7ths, often with a 9th or 11th, two or three looped over 4 or 8 bars, the root left " +
      "to the bass. Stab them short and syncopated, clear of the main kick hits. Deep house leans on them most."),
    part("melody", [],
      "One simple melody through a track, perhaps with a second in another octave joining it.",
      "One simple melody may carry a track; a second, in another octave, can enter alone and then join it."),
    part("groove", ["write_pattern", "transform_notes"],
      "Four on the floor at 115–130 bpm, clap on 2 and 4, open hat on the off-beats, ghost hits, and swing to taste.",
      "Four on the floor at 115–130 bpm: kick on every beat, clap on 2 and 4, open hat on each off-beat " +
      "(write_pattern's house pattern), quiet ghost hats and snares on 16ths. Chicago house stays near straight " +
      "(swing about 50–60) and tech house swings harder (about 60–75): how much the 16ths swing is a choice. Tech " +
      "house keeps the kick short, and 16th snare rolls close 8- or 16-bar sections.",
      { tempo: [HOUSE_TEMPO] }),
    part("bass", [],
      "The bass on the off-beats, on the roots, or leading with a few notes that jump octaves.",
      "The bass sits on the off-beats between kicks, follows the roots with the kick or around it, or leads with a " +
      "few notes jumping octaves; " +
      "tech house keeps to one or two notes in a minor key."),
    part("form", ["copy_bars"],
      "Sections of 16 bars changing every 4 or 8, drum intros and outros to mix on, and breakdowns without kick and bass.",
      "Sections run 16 bars, changing every 4 or 8: copy a block on, then change what plays. Open and close on 16 " +
      "bars or more of mostly drums, to mix in and out on. Breakdowns drop the kick and bass. Chicago house mutes " +
      "the clap for a few bars."),
    part("sound", ["change_track"],
      "Claude says SAW has no sidechain, filter curve or extra percussion, and gives the chords an organ or electric piano.",
      "There is no sidechain, filter curve, rimshot, shaker or conga here: say so, place the bass to clear the " +
      "kick where needed, and build with parts and volume curves. Chords suit organ or electric piano. French house loops a " +
      "short disco phrase, filtered and pumping: write it as notes."),
  ]),
  lensOfParts("dubstep", "Dubstep", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Dark minor harmony: minor and diminished chords, sparse pads, and silence to build tension.",
      "Harmony is dark: minor keys, minor and diminished chords, black keys in chords and riffs. Pads stay sparse, " +
      "and silence builds tension."),
    part("melody", [],
      "Riffs from a few chosen notes, each part in a narrow range, jumping an octave in the last bar of 4 or 8.",
      "Riffs take a few chosen notes of the scale, each part in a narrow range; the last bar of 4 or 8 may jump an " +
      "octave up."),
    part("groove", ["write_notes", "transform_notes", "copy_bars"],
      "Half time at 135–145 bpm: kick on 1, snare and clap on 3, off-beat hats in two-bar loops, straight or swung.",
      "Work at about 140 bpm (135–145) in half time, so it feels like 70: kick on beat 1 with a few off-beat kicks, " +
      "snare on beat 3, layered with a clap. Beats loop over two bars, copied on. Hats sit on off-beats, syncopated " +
      "and varied in velocity, resting around the snare; snares may land a touch late. Straight or swung is a choice: " +
      "triplets inside the beat swing it. Keep the beat sparse while the bass is busy.",
      { tempo: [DUBSTEP_TEMPO] }),
    part("bass", ["change_track"],
      "The bass leads: a sub bass of long low notes that glide, answered by a brighter bass, in 16-bar phrases.",
      "The bass leads, in 16-bar phrases: long low notes on the sub bass sound, overlapping to glide, answered by a " +
      "brighter bass part, call and response. A line may climb an octave at a section's end."),
    part("form", [],
      "Builds of rolled drums and rising lines into the drop, where the bass enters; breakdowns are optional.",
      "Build with rolled drums and rising lines into the drop, where the bass comes in and the drums fill out. A " +
      "breakdown is optional and may sit mid-track. Tracks run four minutes or more, for mixing."),
    part("sound", ["change_track", "check_mix"],
      "Claude says SAW has no wobble, growl, sidechain or filter curve; the kick sits above the sub; dub's echoes need effect plugins.",
      "There is no wobble (a filter swept in time), growl, sidechain, filter curve, tambourine or rimshot here: " +
      "say so, and write the bass's notes and rhythm for a wobble added later. Keep the kick above the sub and " +
      "leads in the mids. Dub's reverb and delay, and distortion, need effect plugins found here: send to a bus " +
      "with them."),
  ]),
  lensOfParts("afrobeats", "Afrobeats", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, ["voice_chords"],
      "An afrobeats track may start from its chords; amapiano's are jazzy 7ths and 9ths, a ii–V–I among them, on electric piano or a pad.",
      "An afrobeats track may start from its chords. Amapiano's chords are jazzy: 7ths and 9ths, with a " +
      "ii–V–I among them, on electric piano or a pad."),
    part("melody", [],
      "Singing percussive or soulful by choice; amapiano adds short off-beat horn or bird-call accents.",
      "Over locked drums, the singing is percussive or smooth and soulful, a choice. In amapiano, short accents " +
      "off the beat, a horn or a bird call, keep time."),
    part("groove", ["write_notes", "copy_bars"],
      "Afrobeats' locked, percussion-packed drums with the kick placed by choice; amapiano's 108–115 bpm, kick on every beat and 16th shaker.",
      "Two styles, afrobeats and amapiano: tell them by the groove, or ask. Afrobeats is mid-tempo (about 90–115 " +
      "bpm, common practice): drums hit hard and locked tight, with percussion layered over them. " +
      "Where the afrobeats kick lands is common practice, not taught: on 1, the and of 2 and 4 (3+3+2), or on 1 " +
      "and 3, a choice. Amapiano runs at 108–115 bpm: a kick on every beat, a shaker on every 16th, an open hat on " +
      "the off-beats and congas in a clave-like figure, in four-bar loops."),
    part("bass", ["change_track"],
      "In amapiano the log drum carries the bass in short syncopated notes; Claude writes its line on a bass track.",
      "In amapiano, the log drum is the bass: a short, punchy pitched hit playing syncopated notes that " +
      "follow the chords, often layered with a matching sub. Write its line on the bass or sub bass sound."),
    part("form", ["copy_bars"],
      "Afrobeats songs are short, verses and hooks; amapiano opens on drums and changes parts every 4 or 8 bars.",
      "Afrobeats songs are short: smooth verses and catchy hooks. Amapiano opens on the beat alone, then adds or " +
      "takes away parts every 4 or 8 bars."),
    part("sound", ["change_track", "check_mix"],
      "Claude says SAW has no shaker, rimshot, conga or log drum; percussion mixed bright and forward, the low end smooth.",
      "There is no shaker, rimshot, conga or log drum sound here: say so; closed hats can carry the shaker's 16ths, " +
      "loud on the 8ths and softer between. Mix the percussion bright and forward, fills on a track of their own, " +
      "a smooth low end, the mix wide."),
  ]),
  lensOfParts("reggae", "Reggae", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, [],
      "Plain major and minor triads, often a two-chord vamp, the skank's chords short and clear of the bass.",
      "Chords are plain major and minor triads, often a vamp of two (I and bVII, i and iv, vi and V). " +
      "Major and minor keys are equally common. Keep the skank's chords short, mid-register, clear of the bass."),
    part("melody", [],
      "Bluesy leads on brass, flute or lead, from the minor pentatonic, with the vocal phrased freely.",
      "Leads (brass, flute, or lead for a melodica) stay bluesy, from the minor pentatonic; the vocal phrases " +
      "freely."),
    part("groove", ["write_pattern", "write_notes", "transform_notes"],
      "One drop, rockers or steppers, written with the drop on beat 3, the skank on 2 and 4 and the organ bubbling between.",
      "Write the drop on beat 3, as write_pattern's one drop does: beat 1 empty, kick and snare together on 3. Rockers: kick on 1 and 3. Steppers: kick on every beat. The skank, short chords, hits 2 and " +
      "4; at half this tempo, two bars as one, the drop falls on 2 and 4 and the skank on every and, the same " +
      "groove. Single or double chop is a choice. The organ bubbles low on the 8ths between beats. Hats are " +
      "usually swung; straight is a choice. A snare on the last 8th closes each four bars."),
    part("bass", [],
      "The bass carries the tune: a short repeated riff with rests, a touch behind the beat, starting on 1 or after it.",
      "The bass carries the tune: a short repeated riff with rests, on roots, 3rds and 5ths, starting on 1 or " +
      "after it, a touch behind the beat."),
    part("form", ["copy_bars"],
      "A riddim of drums and bass reused under versions; a dub drops the vocal and brings parts in and out.",
      "A riddim (drums and bass) loops and is reused under versions. A dub drops the vocal and brings parts in " +
      "and out a fraction before the beat, then drums and bass back together."),
    part("sound", ["change_track", "check_mix"],
      "Claude says SAW has no guitar, rim, crash, melodica, tape echo or spring reverb; the skank goes on electric piano or organ.",
      "No guitar, rim, crash, melodica, tape echo or spring reverb here: say so. Skank on electric piano or organ, " +
      "bubble on organ, snare for the rim. Keep the bass loud. Dub's echoes and reverb need effect plugins found " +
      "here, on a bus: echoes in triplets, reverb thrown on one snare hit."),
  ]),
  lensOfParts("scoring", "Scoring", [
    harmony({ voiceLeading: LOOSE, offersSchemata: false }, ["rewrite_chords"],
      "A held or pulsed low pedal steadies a scene, and chords that clash with it raise tension.",
      "A pedal, one low note held or pulsed under moving chords, steadies a scene; chords that clash with it, or " +
      "turn from major to minor, raise tension, and a return to rest releases it."),
    part("melody", ["transform_notes", "copy_bars", "rewrite_chords", "change_track"],
      "Short themes for characters, places or ideas, brought back changed as the story moves.",
      "Give each character, place or idea a short theme; a rhythm or a chord sequence can be one. Bring it back " +
      "changed as the story moves: in another key or mode, inverted, in longer or shorter notes, cut to a fragment, " +
      "reharmonised, or on another instrument."),
    part("form", ["copy_bars", "transform_notes", "change_track"],
      "Cues spotted by where they start and stop, restrained under dialogue, and game music as loops, layers or segments.",
      "Spot first: agree where each cue starts and stops and what it does. Not every moment needs music; a pause " +
      "can stay silent. Under dialogue, stay out of the voice's way. A sting of a few seconds marks a " +
      "moment or states the theme. Build suspense with a figure that climbs as it repeats or with parts added; " +
      "thin them to release. For a game: loops whose end leads back to their start; layers on one tempo, key and " +
      "length, each a group of instruments, right in any mix; or segments starting on bar lines, joined audibly or " +
      "seamlessly, a choice."),
    part("sound", ["set_project", "change_track"],
      "Claude says SAW has no picture, hit points or tempo changes, and lands a hit by nudging the tempo onto a bar line.",
      "There's no picture, timecode, hit point, or tempo or meter change here: say so. For a choir, harp, " +
      "timpani or celeste, use an instrument plugin found here, or say so. Work a scene's seconds into bars at the tempo; to land one hit, nudge the " +
      "tempo so it falls on a bar line. Keep at most three independent parts, the rest doubling them. Give each " +
      "layer or stem its own track: the user's export writes a sound file for each."),
  ]),
  lensOfParts("prog-metal", "Prog Metal", [
    harmony({ voiceLeading: LOOSE_PARALLELS_FINE, offersSchemata: false }, ["write_notes"],
      "Metal's power chords coloured with 7ths, 9ths and modes, high notes ringing over a moving bass.",
      "Colour power chords with a 7th, 9th, minor 3rd or major 7th; let high notes ring over a moving bass. Modes " +
      "join minor: dorian (minor with a major 6th), lydian (major with a raised 4th), phrygian (minor with a flat 2nd)."),
    part("melody", ["write_notes"],
      "Leads that float over changing meters on held notes, and lines harmonised in 3rds or 6ths.",
      "A lead may float on held notes over changing meters; a 3rds or 6ths line harmonises it."),
    part("groove", ["write_notes"],
      "Odd and changing meters and polymeters written as riffs across the song's bars, with a steady cymbal and half-time breakdowns.",
      "An odd meter has 5, 7 or 11 beats or 8ths a bar, felt in groups of 2, 3 or 4: 7/8 as 2+2+3 or 4+3. " +
      "Changing meters vary bar lengths, as 4/4 then 7/8. In a polymeter a riff of one length loops over a beat " +
      "of another until both meet: seven 8ths over 4/4 meet every 7 bars. A cymbal on the beat holds the pulse. " +
      "Half time (snare on 3) under low notes makes a breakdown: heavy, slower-feeling. A song here has one tempo " +
      "and one meter, fixed when made (4/4, 3/4, 2/4, 5/4, 6/8 or 12/8): say so. Write other meters, meter " +
      "changes and polymeters as riffs of their length across its bars, which won't show them."),
    part("form", ["copy_bars", "transform_notes", "change_track"],
      "Long songs of verses and choruses around a long middle, riffs repeated, clean against heavy, early riffs brought back changed.",
      "Long songs mostly rotate verse and chorus, a long middle of solos, breakdowns or new riffs, and a shortened " +
      "return; opening on riffs heard once each before repeats is a choice. Repeat riffs 2, 4 or 8 times. " +
      "Contrast sections, clean against heavy. Bring an early riff or solo back, changed. Changing key by section " +
      "or holding one is a choice."),
    part("sound", ["change_track"],
      "Claude says SAW has no guitar sound or distortion; heavy parts on bass or lead, clean parts on electric piano, pluck or pad.",
      "No guitar sound or built-in distortion here: say so; use a distortion plugin found here. Heavy parts " +
      "on bass, or lead an octave up; clean parts on electric piano, pluck or pad."),
  ]),
];

export const lensChoice = ({ id, name }: Pick<Lens, "id" | "name">): string => (name.toLowerCase() === id ? id : `${id} (${name})`);

const builtinNamed = (id: string): Lens | undefined => LENSES.find((lens) => lens.id === id);

export interface PartPicked {
  lens: Lens;
  part: LensPart;
}

export const BLEND_ID = "blend";

export const NO_LENS_WORD = "none";

export const BLEND_LIMIT = 600;

export const partIdOf = ({ lens, part }: PartPicked): string => `${lens.id}.${part.kind}`;

export const partNamed = ({ lens, part }: PartPicked): string => `${lens.name} ${kindName(part.kind).toLowerCase()}`;

export function partPicked(id: string): PartPicked | undefined {
  const [lensId, kind, ...more] = id.split(".");
  const lens = builtinNamed(lensId);
  const found = lens?.parts.find((each) => each.kind === kind);
  return lens && found && more.length === 0 ? { lens, part: found } : undefined;
}

export interface Blended {
  picked: PartPicked[];
  replaced: [was: PartPicked, by: PartPicked][];
}

export function blendOf(picked: readonly PartPicked[]): Blended {
  const byKind = new Map<PartKind, PartPicked>();
  const replaced: Blended["replaced"] = [];
  for (const each of picked) {
    const was = byKind.get(each.part.kind);
    if (was !== undefined) replaced.push([was, each]);
    byKind.set(each.part.kind, each);
  }
  return { picked: inKindOrder([...byKind.values()], (each) => each.part.kind), replaced };
}

export const blendNamed = (picked: readonly PartPicked[]): string => picked.map(partNamed).join(", ");

export const bpmWorded = (ranges: readonly BpmRange[]): string =>
  ranges.map(({ low, high }) => (high === null ? `${low} bpm or more` : `${low}–${high} bpm`)).join(" or ");

export const bpmIn = (bpm: number, { low, high }: BpmRange): boolean => bpm >= low && bpm <= (high ?? Infinity);

const overlaps = (a: BpmRange, b: BpmRange): boolean => a.low <= (b.high ?? Infinity) && b.low <= (a.high ?? Infinity);

const feelsApart = (sets: Beat, assumes: Beat): [Feel, Feel] | null =>
  sets.feel !== undefined && assumes.feel !== undefined && sets.feel !== assumes.feel ? [sets.feel, assumes.feel] : null;

const temposApart = ({ tempo: sets }: Beat, { tempo: assumes }: Beat): [readonly BpmRange[], readonly BpmRange[]] | null =>
  sets !== undefined && assumes !== undefined && !assumes.some((range) => sets.some((each) => overlaps(range, each))) ? [sets, assumes] : null;

function clashWith(groove: PartPicked, other: PartPicked): string[] {
  const feels = feelsApart(groove.part.beat, other.part.beat);
  const tempos = temposApart(groove.part.beat, other.part.beat);
  return [
    ...(feels ? [`${partNamed(other)} assumes a ${feels[1]} feel; ${partNamed(groove)} is ${feels[0]}`] : []),
    ...(tempos ? [`${partNamed(other)} assumes ${bpmWorded(tempos[1])}; ${partNamed(groove)} runs at ${bpmWorded(tempos[0])}`] : []),
  ];
}

export function clashesBetween(picked: readonly PartPicked[]): string[] {
  const groove = picked.find((each) => each.part.kind === "groove");
  if (groove === undefined) return [];
  return picked.filter((each) => each !== groove).flatMap((each) => clashWith(groove, each));
}

export const clashesOf = (picked: readonly PartPicked[]): string[] => clashesBetween(picked).map((clash) => `${clash}: follow the groove.`);

const BLEND_OPENING =
  "This project's lens is a blend of the parts below, replacing any lens in earlier messages, until a " +
  "later lens block says otherwise: read the music and suggest changes as each part's musicians work, where it applies. What " +
  "the user asks for wins over the lens.";

const clashLine = (picked: readonly PartPicked[]): string =>
  picked.some((each) => each.part.kind === "groove")
    ? "Where these parts disagree on feel or tempo, follow Groove & drums; on anything else, choose, and tell the user what you chose."
    : "Where these parts disagree, choose, and tell the user what you chose.";

const blendCard = (picked: readonly PartPicked[]): CardWriting => ({
  opening: BLEND_OPENING,
  cardOf: () => [...picked.map(({ lens, part }) => `${kindName(part.kind)}, from ${lens.name}: ${part.text}`), clashLine(picked)].join("\n"),
});

export function blendLens(name: string, picked: readonly PartPicked[]): Lens {
  return lensOfParts(BLEND_ID, name, picked.map((each) => each.part), blendCard(inKindOrder(picked, (each) => each.part.kind)));
}

function lensOfBlend({ name, parts }: LensBlend): PickedLens {
  const picked = blendOf(parts.flatMap((id) => partPicked(id) ?? [])).picked;
  return picked.length === 0 ? NO_LENS : blendLens(name, picked);
}

export const lensOf = (lens: ProjectLens): PickedLens => {
  if (lens === null) return NO_LENS;
  return typeof lens === "string" ? (builtinNamed(lens) ?? NO_LENS) : lensOfBlend(lens);
};

export const lensNamed = (lens: ProjectLens): string => lensOf(lens)?.name ?? "No lens";

const NO_LENS_NAME = "none";

const nameInBlock = (name: string): string => jsonForContext(name.replaceAll('"', "'"));

export const lensBlock = ({ name, opening, card, leansOn }: Lens): string =>
  `<lens name=${nameInBlock(name)}>\n${opening}\n${card}\nTools this lens leans on: ${leansOn.join(", ")}.\n</lens>`;

export const LENS_SET_ASIDE = `<lens name="${NO_LENS_NAME}">\nThis project has no lens now: set aside any lens in earlier messages.\n</lens>`;

const LENS_BLOCK = /<lens name="[^"]+">[\s\S]*?<\/lens>/g;

export const textsOf = (history: readonly ModelMessage[]): string[] =>
  history.flatMap((message) => {
    if (message.role === "user") return [message.text];
    return message.role === "toolResults" ? message.results.map((result) => result.content) : [];
  });

const lastLensBlock = (history: readonly ModelMessage[]): string | null =>
  textsOf(history)
    .flatMap((text) => [...text.matchAll(LENS_BLOCK)].map((match) => match[0]))
    .at(-1) ?? null;

export function lensToSend(history: readonly ModelMessage[], lens: PickedLens): string {
  const said = lastLensBlock(history);
  if (lens === NO_LENS) return said === null || said === LENS_SET_ASIDE ? "" : LENS_SET_ASIDE;
  return said === lensBlock(lens) ? "" : lensBlock(lens);
}

const tokensOf = (text: string): number => Math.ceil(text.length / CHARACTERS_A_TOKEN);

export const partTokens = (lensPart: LensPart): number => tokensOf(lensPart.text);

export const lensTokens = (lens: Lens): number => tokensOf(lensBlock(lens));

export const lensCostWorded = (lens: PickedLens): string | null =>
  lens === NO_LENS ? null : `${lens.name} lens: about ${lensTokens(lens).toLocaleString("en-US")} tokens, sent when picked`;

export const blendTokens = (picked: readonly PartPicked[]): number => lensTokens(blendLens(blendNamed(picked), picked));

export function partToDrop(picked: readonly PartPicked[]): PartPicked {
  const left = picked.map((each) => ({ each, tokens: blendTokens(picked.filter((other) => other !== each)) })).sort((a, b) => b.tokens - a.tokens);
  return (left.find(({ tokens }) => tokens <= BLEND_LIMIT) ?? left[left.length - 1]).each;
}
