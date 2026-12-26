import { noteKey, type NoteView, type PlaceMark, type PlaceRef, type ProjectView, type TrackView } from "../bridge";
import { barBeatOf, sungSyllables, type SungSyllable } from "./lyricStress";
import { meterOf } from "./lyricStressRun";
import { invalidInput, type Checked } from "./toolRequests";
import { placeOf, YOUR_MARK_HERE, type PlaceListed } from "./wordStress/places";
import { bareWordKey, isKnown, stressesOfDigits, withoutEndApostrophes } from "./wordStress/port";

export type PlacesSource = Pick<ProjectView, "placeStresses" | "notes" | "tracks" | "ticksPerBeat" | "ticksPerBar" | "timeSignature">;

export const NO_PLACES_LISTED: readonly PlaceListed[] = [];

export const placeWhere = (tick: number, project: PlacesSource, track: string) => `${barBeatOf(tick, meterOf(project))} on ${track}`;

const sungThere = (note: NoteView, word: string): string | null => {
  const sung = bareWordKey(note.lyric);
  return sung !== "" && withoutEndApostrophes(word).startsWith(sung) ? null : note.lyric.trim();
};

function listedAt(mark: PlaceMark, note: NoteView | undefined, track: TrackView | undefined, project: PlacesSource): PlaceListed[] {
  const answer = stressesOfDigits(YOUR_MARK_HERE, mark.stresses);
  if (!note || !track || !isKnown(answer)) return [];
  return [{ mark, stresses: answer.stresses, where: placeWhere(note.startTick, project, track.name), sungNow: sungThere(note, mark.word) }];
}

export function placesListed(project: PlacesSource): PlaceListed[] {
  if (project.placeStresses.length === 0) return [];
  const notes = new Map(project.notes.map((note) => [`${note.trackId} ${noteKey(note)}`, note]));
  const tracks = new Map(project.tracks.map((track) => [track.id, track]));
  return project.placeStresses.flatMap((mark) => listedAt(mark, notes.get(`${mark.trackId} ${noteKey(mark)}`), tracks.get(mark.trackId), project));
}

const PLACE_TEXT = /^bar (\d+) beat (\d+(?:\.\d+)?) on (.+)$/;

function spellsTheWord(syllables: readonly SungSyllable[], from: number, word: string): boolean {
  const spelled = withoutEndApostrophes(word);
  let heard = "";
  for (let at = from; at < syllables.length && !syllables[at].shared && heard.length < spelled.length; at++) heard += bareWordKey(syllables[at].text);
  return heard === spelled;
}

const SAID_HOW = 'give place as "bar 3 beat 1 on <track>", where the word starts, as check_lyric_stress names it.';

export function placeNamed(project: PlacesSource, text: string, word: string): Checked<PlaceRef> {
  const [, bar, beat, trackName] = PLACE_TEXT.exec(text) ?? [];
  if (!trackName) return invalidInput(`place must be "" for the whole song, or where the word starts: ${SAID_HOW}`);
  const named = project.tracks.filter((each) => each.name === trackName);
  if (named.length !== 1) return invalidInput(`place names the track "${trackName}", which ${named.length === 0 ? "isn't there" : "more than one track is called"}: name it exactly as listed.`);
  const [track] = named;
  const syllables = sungSyllables(project.notes.filter((note) => note.trackId === track.id));
  const at = syllables.findIndex((syllable) => barBeatOf(syllable.startTick, meterOf(project)) === `bar ${bar} beat ${Number(beat)}`);
  if (at < 0 || !spellsTheWord(syllables, at, word)) return invalidInput(`"${word}" is not sung starting at bar ${bar} beat ${beat} on ${trackName}: ${SAID_HOW}`);
  return { request: placeOf(track.id, syllables[at].notes[0]) };
}
