export type DegreeName = string;

export interface Stage {
  bass: DegreeName;
  melody: DegreeName;
  harmony: string;
}

export interface Schema {
  id: string;
  name: string;
  stages: readonly Stage[];
  purpose: string;
  majorOnly: boolean;
}

const stage = (melody: DegreeName, bass: DegreeName, harmony: string): Stage => ({ melody, bass, harmony });

export const SCHEMATA: readonly Schema[] = [
  {
    id: "do_re_mi",
    name: "Do-Re-Mi",
    stages: [stage("1", "1", "I"), stage("2", "7", "V6"), stage("3", "1", "I")],
    purpose: "an opening: the melody climbs three steps while the bass steps down and back to the tonic",
    majorOnly: false,
  },
  {
    id: "romanesca",
    name: "Romanesca",
    stages: [stage("1", "1", "I"), stage("5", "7", "V6"), stage("1", "6", "vi"), stage("1", "3", "I6")],
    purpose: "an opening: the bass falls from the tonic while the melody keeps coming back to it",
    majorOnly: false,
  },
  {
    id: "meyer",
    name: "Meyer",
    stages: [stage("1", "1", "I"), stage("7", "2", "V4/3"), stage("4", "7", "V6/5"), stage("3", "1", "I")],
    purpose: "an opening of two answering halves: away from the tonic and back",
    majorOnly: false,
  },
  {
    id: "prinner",
    name: "Prinner",
    stages: [stage("6", "4", "IV"), stage("5", "3", "I6"), stage("4", "2", "viio6"), stage("3", "1", "I")],
    purpose: "an answer to an opening: melody and bass step down together in tenths to the tonic",
    majorOnly: false,
  },
  {
    id: "monte",
    name: "Monte",
    stages: [stage("b7", "3", "V6/5 of IV"), stage("6", "4", "IV"), stage("1", "#4", "V6/5 of V"), stage("7", "5", "V")],
    purpose: "a sequence that climbs: the same cadence a step higher, building tension in the middle of a section",
    majorOnly: true,
  },
  {
    id: "fonte",
    name: "Fonte",
    stages: [stage("5", "#1", "V6/5 of ii"), stage("4", "2", "ii"), stage("4", "7", "V6/5"), stage("3", "1", "I")],
    purpose: "a sequence that falls: a cadence in the key of ii, then the same a step lower in the home key",
    majorOnly: true,
  },
  {
    id: "quiescenza",
    name: "Quiescenza",
    stages: [stage("b7", "1", "I7"), stage("6", "1", "IV6/4"), stage("7", "1", "viio7 over the tonic"), stage("1", "1", "I")],
    purpose: "a settling after a cadence, over a held tonic in the bass",
    majorOnly: true,
  },
];

export const SCHEMA_IDS = SCHEMATA.map(({ id }) => id);

export const keysFor = <Key extends { minor: boolean }>(schema: Schema, keys: readonly Key[]): Key[] => keys.filter((key) => !(schema.majorOnly && key.minor));

export const schemaOf = (id: string): Schema | undefined => SCHEMATA.find((schema) => schema.id === id);
