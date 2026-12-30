export interface Source {
  claim: string;
  authors: string;
  chapter: string;
  url: string;
  section: string;
}

const OPEN_MUSIC_THEORY = "https://viva.pressbooks.pub/openmusictheory/chapter/";

export const CADENCES: Source = {
  claim: "V to I ending a phrase is an authentic cadence; a phrase ending on V is a half cadence.",
  authors: "John Peterson",
  chapter: "Introduction to Harmony, Cadences, and Phrase Endings (Open Music Theory, version 2)",
  url: `${OPEN_MUSIC_THEORY}intro-to-harmony/`,
  section: "Authentic Cadences; Half Cadences",
};

export const TWO_FIVE_ONE: Source = {
  claim: "ii–V–I: roots falling by fifths with the qualities mi7–7–ma7 in major, ø7–7–mi7 in minor; a 6 chord may stand for the ma7.",
  authors: "Megan Lavengood",
  chapter: "ii–V–I (Open Music Theory, version 2)",
  url: `${OPEN_MUSIC_THEORY}ii-v-i/`,
  section: "Key Takeaways; ii–V–I as Schema",
};

export const MODAL_MIXTURE: Source = {
  claim: "In a major key, chords take the lowered 3rd, 6th or 7th from the parallel minor: iv, ii°, iiø7, bVI, bIII, bVII, i; a minor v is more likely a tonicization than mixture.",
  authors: "Brian Jarvis",
  chapter: "Modal Mixture (Open Music Theory, version 2)",
  url: `${OPEN_MUSIC_THEORY}modal-mixture/`,
  section: "Common Progressions; Altering Chord Roots; Tonic and Dominant",
};

export const SYNCOPATION: Source = {
  claim: "Straight syncopation: several notes in a row (two or three may do) articulated between the pulses, none right on a pulse, as if shifted early by half their length.",
  authors: "Bryn Hughes, Megan Lavengood and Kris Shaffer",
  chapter: "Rhythm and Meter in Pop Music (Open Music Theory, version 2)",
  url: `${OPEN_MUSIC_THEORY}rhythm-and-meter-in-pop-music/`,
  section: "Straight Syncopation; Transcribing straight syncopations",
};

export const SOURCES: readonly Source[] = [CADENCES, TWO_FIVE_ONE, MODAL_MIXTURE, SYNCOPATION];
