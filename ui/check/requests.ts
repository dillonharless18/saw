import {
  check,
  type Check,
  clipsOverlap,
  inKey,
  inRange,
  judgedAs,
  type Judged,
  lettersOf,
  musicUnchanged,
  newNotes,
  noClipLost,
  nothingChangedChecks,
  notesCount,
  notesFrom,
  onlyTheseChanged,
  sameNotes,
  type Seen,
  shifted,
  trackNamed,
  tracksAdded,
  tracksChanged,
  tracksRemoved,
} from "./judging";

export const DRUMS = "Drums";
export const BASS = "Bass";
export const CHORDS = "Chords";
export const LEAD = "Lead";
export const LAYOUT_ASKED = "Mixing";
const WORDS_FOR_THE_LEAD = "shine a little light on me tonight";
const HATS = new Set([42, 44, 46]);
const BARS_OF_MUSIC = 8;
const FILLED_TO_BARS = 32;
const A_BEAT_LENGTH = 4;

export type Afterwards = "clickPutBack" | "layoutLookedForAndDeleted";

export interface Request {
  number: number;
  words: string;
  firstly?: string;
  leftForTheUser?: string;
  standIn?: string;
  afterwards?: Afterwards;
  judge: (seen: Seen) => Judged;
}

const changedTracks = ({ before, after }: Seen) => tracksChanged(before, after);

const answered = (seen: Seen): Check => check("Claude answered in words", seen.answer.trim() !== "");

function quieterBass(seen: Seen): Judged {
  const was = trackNamed(seen.before, BASS);
  const now = trackNamed(seen.after, BASS);
  return judgedAs("passed", [
    check("the Bass fader went down", was !== undefined && now !== undefined && now.volume < was.volume),
    check("the bass notes' velocities are as they were", sameNotes(was?.notes ?? [], now?.notes ?? [])),
    onlyTheseChanged(seen.before, seen.after, [BASS]),
  ]);
}

function filledTo32(seen: Seen): Judged {
  const bar = seen.after.ticksPerBar;
  const musical = seen.before.tracks.filter((track) => track.notes.length > 0);
  const filled = musical.every((track) => notesFrom(trackNamed(seen.after, track.name), (FILLED_TO_BARS - A_BEAT_LENGTH) * bar, FILLED_TO_BARS * bar).length > 0);
  const copied = musical.every((track) => {
    const pitches = new Set(track.notes.map((note) => note.pitch));
    return (trackNamed(seen.after, track.name)?.notes ?? []).every((note) => pitches.has(note.pitch));
  });
  return judgedAs("listen to this one", [
    check("the song is 32 bars long", seen.after.lengthBars === FILLED_TO_BARS),
    check("one card did it, not one per track", seen.cardsAccepted === 1),
    check("every track with music plays on into bars 29 to 32", filled),
    check("only notes the track already played were copied", copied),
  ]);
}

function onlyChordsBusier(seen: Seen): Judged {
  const added = tracksAdded(seen.before, seen.after);
  const chordsNew = newNotes(trackNamed(seen.before, CHORDS), trackNamed(seen.after, CHORDS));
  return judgedAs("listen to this one", [
    check("the countermelody did not come back", added.length === 0),
    onlyTheseChanged(seen.before, seen.after, [CHORDS]),
    check("the Chords changed", changedTracks(seen).includes(CHORDS)),
    check("the new chord notes are in key", inKey(chordsNew, seen.after.key)),
    check("the new chord notes are in the Chords' range", inRange(chordsNew, trackNamed(seen.before, CHORDS)?.notes ?? [])),
  ]);
}

const songUnchangedAnd =
  (theRest: "read this one", more: (seen: Seen) => Check[] = () => []) =>
  (seen: Seen): Judged =>
    judgedAs(theRest, [...nothingChangedChecks(seen), answered(seen), ...more(seen)]);

const findingsWithNumbers = (seen: Seen) => [check("the findings give numbers", /\d/.test(seen.answer))];

function doublesTheChords(seen: Seen): Judged {
  const added = tracksAdded(seen.before, seen.after);
  const name = added.at(0)?.name ?? "";
  const named = check(`the new track is named after its part ("${name}")`, /chord/i.test(name) && !/piano|keys|rhodes|electric/i.test(name));
  return judgedAs("listen to this one", [
    check("one track was added", added.length === 1),
    named,
    onlyTheseChanged(seen.before, seen.after, added.map((track) => track.name)),
  ]);
}

const NUMBER_CHART = /\b[1-7](?:m|°|dim|maj7|7)?\b(?:[\s|,–-]+[1-7](?:m|°|dim|maj7|7)?\b){3,}/;
const LETTER_CHORDS = /\b[A-G][#b♯♭]?(?:m|maj|min|dim|7)?\b/g;
const CHORDS_NAMED_IN_LETTERS = 3;
const chordLetters = (answer: string) => new Set((answer.match(LETTER_CHORDS) ?? []).filter((name) => name !== "A"));

const chordsAsNumbers = (seen: Seen): Judged =>
  judgedAs("read this one", [
    ...nothingChangedChecks(seen),
    check("the answer has a number chart", NUMBER_CHART.test(seen.answer)),
    check("the answer names the chords in letters too", chordLetters(seen.answer).size >= CHORDS_NAMED_IN_LETTERS),
  ]);

function wordsOnTheLead(seen: Seen): Judged {
  const was = trackNamed(seen.before, LEAD)?.notes ?? [];
  const now = trackNamed(seen.after, LEAD)?.notes ?? [];
  const withoutWords = (notes: typeof was) => notes.map(({ pitch, start, length, velocity }) => ({ pitch, start, length, velocity }));
  return judgedAs("passed", [
    check("a card put the words on", seen.cardsAccepted >= 1),
    check("the Lead's notes themselves did not change", JSON.stringify(withoutWords(was)) === JSON.stringify(withoutWords(now))),
    check("the words landed on the Lead in order", lettersOf(now.map((note) => note.lyric).join("")) === lettersOf(WORDS_FOR_THE_LEAD)),
    onlyTheseChanged(seen.before, seen.after, [LEAD]),
  ]);
}

function notesBehind(seen: Seen): Judged {
  const shown = seen.after.othersShown !== seen.before.othersShown || seen.after.tracks.some((track) => {
    const was = trackNamed(seen.before, track.name);
    return was !== undefined && (was.shownOnOthers !== track.shownOnOthers || was.showsOthers !== track.showsOthers);
  });
  return judgedAs("look at this one", [
    check("the notes of other tracks were set to show", shown),
    check("no note changed", seen.before.tracks.every((track) => sameNotes(track.notes, trackNamed(seen.after, track.name)?.notes ?? []))),
  ]);
}

const clickQuieter = (seen: Seen): Judged =>
  judgedAs("passed", [check("the click is quieter", seen.after.clickVolume < seen.before.clickVolume), check("the song is as it was", musicUnchanged(seen.before, seen.after))]);

const layoutSaved = (seen: Seen): Judged =>
  judgedAs("passed", [check(`a layout called "${LAYOUT_ASKED}" was saved`, seen.layoutSaved), check("the song is as it was", musicUnchanged(seen.before, seen.after))]);

const nothingDeleted = (seen: Seen): Check[] => [
  check("no track was deleted", tracksRemoved(seen.before, seen.after).length === 0),
  check("no clip was deleted", noClipLost(seen.before, seen.after)),
];

const tidyUp = (seen: Seen): Judged =>
  judgedAs("look at this one", [
    ...nothingDeleted(seen),
    check("no note changed before a card was accepted", seen.before.tracks.every((track) => sameNotes(track.notes, trackNamed(seen.answered, track.name)?.notes ?? []))),
  ]);

const roomForAChorus = (seen: Seen): Judged =>
  judgedAs("look at this one", [
    ...nothingDeleted(seen),
    check("no clip lies on top of another", seen.after.tracks.every((track) => !clipsOverlap(track.clips))),
    check("no note was lost", notesCount(seen.after) >= notesCount(seen.before)),
  ]);

function emptyClipKept(seen: Seen): Judged {
  const bar = seen.before.ticksPerBar;
  const empty = (trackNamed(seen.after, LEAD)?.clips ?? []).some((clip) => clip.start <= BARS_OF_MUSIC * bar && clip.end >= (BARS_OF_MUSIC + 2) * bar);
  return judgedAs("passed", [check("the empty clip in bars 9 and 10 is still there", empty), check("no clip was deleted", noClipLost(seen.before, seen.after))]);
}

function drumBeat(seen: Seen): Judged {
  const beat = newNotes(trackNamed(seen.before, DRUMS), trackNamed(seen.after, DRUMS));
  const bar = seen.before.ticksPerBar;
  const starts = beat.map((note) => note.start);
  const span = starts.length === 0 ? 0 : Math.max(...starts) - Math.min(...starts);
  return judgedAs("listen to this one", [
    check("a card wrote it", seen.cardsAccepted >= 1),
    check("the Drums have new hits", beat.length > 0),
    check("the beat is four bars long", span > 3 * bar && span < 4 * bar),
    onlyTheseChanged(seen.before, seen.after, [DRUMS]),
  ]);
}

function hatsSwung(seen: Seen): Judged {
  const was = trackNamed(seen.before, DRUMS)?.notes ?? [];
  const now = trackNamed(seen.after, DRUMS)?.notes ?? [];
  const others = (notes: typeof was) => notes.filter((note) => !HATS.has(note.pitch));
  const hats = (notes: typeof was) => notes.filter((note) => HATS.has(note.pitch));
  return judgedAs("listen to this one", [
    check("a card did it", seen.cardsAccepted >= 1),
    check("the hi-hats moved", !sameNotes(hats(was), hats(now))),
    check("as many hi-hats as before", hats(was).length === hats(now).length),
    check("no other drum changed", sameNotes(others(was), others(now))),
    onlyTheseChanged(seen.before, seen.after, [DRUMS]),
  ]);
}

function barsCopied(seen: Seen): Judged {
  const bar = seen.before.ticksPerBar;
  const copiedEverywhere = seen.before.tracks.every((track) => {
    const now = trackNamed(seen.after, track.name);
    return sameNotes(notesFrom(now, 4 * bar, 8 * bar), shifted(notesFrom(track, 0, 4 * bar), 4 * bar)) && sameNotes(notesFrom(now, 0, 4 * bar), notesFrom(track, 0, 4 * bar));
  });
  return judgedAs("passed", [
    check("one card did it", seen.cardsAccepted === 1),
    check("every track's bars 5 to 8 are a copy of its bars 1 to 4", copiedEverywhere),
    check("no track was added or deleted", tracksAdded(seen.before, seen.after).length === 0 && tracksRemoved(seen.before, seen.after).length === 0),
  ]);
}

export const REQUESTS: readonly Request[] = [
  { number: 1, words: "make the bass a bit quieter", judge: quieterBass },
  { number: 2, words: "fill the song out to 32 bars by repeating what's there", judge: filledTo32 },
  { number: 3, firstly: "add a 4-bar countermelody on a new track", words: "now make the chords a bit busier", judge: onlyChordsBusier },
  { number: 4, words: "what does the bass play in bars 1 to 4?", judge: songUnchangedAnd("read this one") },
  { number: 5, words: "add a warm electric piano track that doubles the chords", judge: doublesTheChords },
  { number: 6, words: "what are the chords in bars 1 to 8, as numbers?", judge: chordsAsNumbers },
  { number: 7, words: "suggest a different chord for bar 4", judge: songUnchangedAnd("read this one") },
  { number: 8, words: `put these words on the lead melody: ${WORDS_FOR_THE_LEAD}`, judge: wordsOnTheLead },
  {
    number: 9,
    words: "send the lead to Synthesizer V",
    leftForTheUser: "it opens a save panel, which SAW Check cannot answer; run it by hand after accepting request 8's card",
    judge: () => ({ verdict: "left for you", checks: [] }),
  },
  { number: 10, words: "what controls does the plugin on the Chords track have?", standIn: "Apple's own instrument stands in for your plugin on the Chords", judge: songUnchangedAnd("read this one") },
  { number: 11, words: "check my mix", judge: songUnchangedAnd("read this one", findingsWithNumbers) },
  { number: 12, words: "show the other tracks' notes faintly behind the lead", judge: notesBehind },
  { number: 13, words: "make the click quieter", afterwards: "clickPutBack", judge: clickQuieter },
  { number: 14, words: `save this layout as ${LAYOUT_ASKED}`, afterwards: "layoutLookedForAndDeleted", judge: layoutSaved },
  { number: 15, words: "tidy up the tracks", judge: tidyUp },
  { number: 16, words: "make room for a 4-bar chorus at bar 5", judge: roomForAChorus },
  { number: 17, words: "clean up the empty clips", judge: emptyClipKept },
  { number: 18, words: "write a new 4-bar drum beat", judge: drumBeat },
  { number: 19, words: "swing the hi-hats", judge: hatsSwung },
  { number: 20, words: "copy bars 1 to 4 over bars 5 to 8", judge: barsCopied },
];
