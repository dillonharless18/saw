import type { PlaceRef, PlaceStress, ProjectView } from "../bridge";
import { barOf, beatOf, sungSyllables, type SungSyllable } from "./lyricStress";
import { meterOf } from "./lyricStressRun";
import { invalidInput, type Checked } from "./toolRequests";
import { isSamePlace, placeOf } from "./wordStress/places";
import { isKnown, stressesOfDigits, wordKey, type Stress } from "./wordStress/port";

export type PlacesSource = Pick<ProjectView, "placeStresses" | "notes" | "tracks" | "ticksPerBeat" | "ticksPerBar" | "timeSignature">;

export interface PlaceListed {
  mark: PlaceStress;
  stresses: readonly Stress[];
  where: string;
}

export const NO_PLACES_LISTED: readonly PlaceListed[] = [];

const whereOf = (bar: number, beat: number, track: string) => `bar ${bar} beat ${beat} on ${track}`;

function listedAt(project: PlacesSource, mark: PlaceStress): PlaceListed[] {
  const note = project.notes.find((each) => isSamePlace(placeOf(each.trackId, each), mark));
  const track = project.tracks.find((each) => each.id === mark.trackId);
  const answer = stressesOfDigits("", mark.stresses);
  if (!note || !track || !isKnown(answer)) return [];
  const meter = meterOf(project);
  return [{ mark, stresses: answer.stresses, where: whereOf(barOf(note.startTick, meter), beatOf(note.startTick, meter), track.name) }];
}

export const placesListed = (project: PlacesSource): PlaceListed[] => project.placeStresses.flatMap((mark) => listedAt(project, mark));

const PLACE_TEXT = /^bar (\d+) beat (\d+(?:\.\d+)?) on (.+)$/;

const startsWord = (syllable: SungSyllable, word: string) => {
  const sung = wordKey(syllable.text);
  return !syllable.shared && sung !== "" && word.startsWith(sung);
};

export function placeNamed(project: PlacesSource, text: string, word: string): Checked<PlaceRef> {
  const [, bar, beat, trackName] = PLACE_TEXT.exec(text) ?? [];
  if (!trackName) return invalidInput('place must be "" for the whole song, or where the word starts, as "bar 3 beat 1 on <track>", the track named exactly as listed.');
  const track = project.tracks.find((each) => each.name === trackName);
  if (!track) return invalidInput(`place names the track "${trackName}", which isn't there: name it exactly as listed.`);
  const meter = meterOf(project);
  const startingThere = sungSyllables(project.notes.filter((note) => note.trackId === track.id)).find(
    (syllable) => barOf(syllable.startTick, meter) === Number(bar) && beatOf(syllable.startTick, meter) === Number(beat),
  );
  if (!startingThere || !startsWord(startingThere, word))
    return invalidInput(`No sung syllable of "${word}" starts at bar ${bar} beat ${beat} on ${trackName}: give the bar and beat where the word starts, as check_lyric_stress names them.`);
  return { request: placeOf(track.id, startingThere.notes[0]) };
}
