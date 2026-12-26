export type DegreeName = string;

export interface Harmony {
  major: string;
  minor: string | null;
}

export interface Stage {
  bass: DegreeName;
  melody: DegreeName;
  harmony: Harmony;
}

export interface Schema {
  id: string;
  name: string;
  stages: readonly Stage[];
  purpose: string;
  alsoHeard: readonly (readonly DegreeName[])[];
}

const stage = (melody: DegreeName, bass: DegreeName, major: string, minor: string): Stage => ({ melody, bass, harmony: { major, minor } });

const majorOnlyStage = (melody: DegreeName, bass: DegreeName, major: string): Stage => ({ melody, bass, harmony: { major, minor: null } });

export const SCHEMATA: readonly Schema[] = [
  {
    id: "do_re_mi",
    name: "Do-Re-Mi",
    stages: [stage("1", "1", "I", "i"), stage("2", "7", "V6", "V6"), stage("3", "1", "I", "i")],
    purpose: "an opening: the melody climbs three steps while the bass steps down and back to the tonic",
    alsoHeard: [],
  },
  {
    id: "romanesca",
    name: "Romanesca (the galant kind)",
    stages: [stage("1", "1", "I", "i"), stage("5", "7", "V6", "v6"), stage("1", "6", "vi", "VI"), stage("1", "3", "I6", "i6")],
    purpose: "an opening: the bass falls from the tonic while the melody keeps coming back to it",
    alsoHeard: [],
  },
  {
    id: "romanesca_pachelbel",
    name: "Romanesca (the Pachelbel kind)",
    stages: [stage("3", "1", "I", "i"), stage("2", "5", "V", "v"), stage("1", "6", "vi", "VI"), stage("7", "3", "iii", "III")],
    purpose: "an opening: the bass drops a fourth and climbs a step, over and over, while the melody walks down the scale; the bass of Pachelbel's Canon and many pop songs",
    alsoHeard: [["1", "7", "6", "5"]],
  },
  {
    id: "romanesca_stepwise",
    name: "Romanesca (the stepwise kind)",
    stages: [stage("3", "1", "I", "i"), stage("2", "7", "V6", "v6"), stage("1", "6", "vi", "VI"), stage("7", "5", "iii6", "III6")],
    purpose: "an opening: the bass walks down the scale from the tonic, a step at a time, under a melody walking down with it",
    alsoHeard: [["3", "5", "1", "3"]],
  },
  {
    id: "meyer",
    name: "Meyer",
    stages: [stage("1", "1", "I", "i"), stage("7", "2", "V4/3", "V4/3"), stage("4", "7", "V6/5", "V6/5"), stage("3", "1", "I", "i")],
    purpose: "an opening of two answering halves: away from the tonic and back",
    alsoHeard: [],
  },
  {
    id: "prinner",
    name: "Prinner",
    stages: [stage("6", "4", "IV", "iv"), stage("5", "3", "I6", "i6"), stage("4", "2", "viio6", "viio6"), stage("3", "1", "I", "i")],
    purpose: "an answer to an opening: melody and bass step down together in tenths to the tonic",
    alsoHeard: [],
  },
  {
    id: "monte",
    name: "Monte",
    stages: [majorOnlyStage("b7", "3", "V6/5 of IV"), majorOnlyStage("6", "4", "IV"), majorOnlyStage("1", "#4", "V6/5 of V"), majorOnlyStage("7", "5", "V")],
    purpose: "a sequence that climbs: the same cadence a step higher, building tension in the middle of a section",
    alsoHeard: [],
  },
  {
    id: "fonte",
    name: "Fonte",
    stages: [majorOnlyStage("5", "#1", "V6/5 of ii"), majorOnlyStage("4", "2", "ii"), majorOnlyStage("4", "7", "V6/5"), majorOnlyStage("3", "1", "I")],
    purpose: "a sequence that falls: a cadence in the key of ii, then the same a step lower in the home key",
    alsoHeard: [],
  },
  {
    id: "quiescenza",
    name: "Quiescenza",
    stages: [majorOnlyStage("b7", "1", "V7/IV over the tonic"), majorOnlyStage("6", "1", "IV6/4"), majorOnlyStage("7", "1", "viiø7 over the tonic"), majorOnlyStage("1", "1", "I")],
    purpose: "a settling after a cadence, over a held tonic in the bass",
    alsoHeard: [],
  },
];

export const SCHEMA_IDS = SCHEMATA.map(({ id }) => id);

export const heardForms = (schema: Schema): Schema[] => [
  schema,
  ...schema.alsoHeard.map((melody) => ({ ...schema, stages: schema.stages.map((stage, at) => ({ ...stage, melody: melody[at] })) })),
];

export const isMajorOnly = (schema: Schema): boolean => schema.stages.some(({ harmony }) => harmony.minor === null);

export const fitsKey = (schema: Schema, key: { minor: boolean }) => !(isMajorOnly(schema) && key.minor);

export function harmonyIn(schema: Schema, key: { minor: boolean }): string[] {
  return schema.stages.map(({ harmony }) => {
    if (!key.minor) return harmony.major;
    if (harmony.minor === null) throw new Error(`the ${schema.name} is written in major keys only`);
    return harmony.minor;
  });
}

export const schemaOf = (id: string): Schema | undefined => SCHEMATA.find((schema) => schema.id === id);
