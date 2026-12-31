export const ACCEPTED_IN_PREFERENCE_ORDER = [
  "MIT",
  "Apache-2.0",
  "BSD-3-Clause",
  "BSD-2-Clause",
  "ISC",
  "Zlib",
  "Unicode-3.0",
  "MPL-2.0",
  "Unlicense",
  "0BSD",
  "MIT-0",
  "CC0-1.0",
] as const;

export type AcceptedLicence = (typeof ACCEPTED_IN_PREFERENCE_ORDER)[number];

type Choices = readonly (readonly string[])[];

const tokensOf = (expression: string): string[] =>
  expression
    .replaceAll("/", " OR ")
    .replaceAll("(", " ( ")
    .replaceAll(")", " ) ")
    .split(/\s+/)
    .filter((token) => token !== "");

const everyPairing = (left: Choices, right: Choices): Choices => left.flatMap((one) => right.map((other) => [...one, ...other]));

interface Reading {
  readonly choices: Choices;
  readonly rest: readonly string[];
}

function readAny(tokens: readonly string[]): Reading {
  const first = readAll(tokens);
  if (first.rest[0] !== "OR") return first;
  const next = readAny(first.rest.slice(1));
  return { choices: [...first.choices, ...next.choices], rest: next.rest };
}

function readAll(tokens: readonly string[]): Reading {
  const first = readOne(tokens);
  if (first.rest[0] !== "AND") return first;
  const next = readAll(first.rest.slice(1));
  return { choices: everyPairing(first.choices, next.choices), rest: next.rest };
}

function readOne(tokens: readonly string[]): Reading {
  const [token, ...rest] = tokens;
  if (token === undefined) throw new Error("A licence expression ended too soon");
  if (token === "(") {
    const inside = readAny(rest);
    if (inside.rest[0] !== ")") throw new Error("A licence expression has a bracket left open");
    return { choices: inside.choices, rest: inside.rest.slice(1) };
  }
  if (rest[0] === "WITH" && rest[1] !== undefined) return { choices: [[`${token} WITH ${rest[1]}`]], rest: rest.slice(2) };
  return { choices: [[token]], rest };
}

export function choicesIn(expression: string): Choices {
  const reading = readAny(tokensOf(expression));
  if (reading.rest.length > 0) throw new Error(`A licence expression has more after its end: ${expression}`);
  return reading.choices.map((choice) => [...new Set(choice)]);
}

export const isAccepted = (licence: string): licence is AcceptedLicence => (ACCEPTED_IN_PREFERENCE_ORDER as readonly string[]).includes(licence);

const rankOf = (licence: AcceptedLicence) => ACCEPTED_IN_PREFERENCE_ORDER.indexOf(licence);

const ranksOf = (choice: readonly AcceptedLicence[]) => choice.map(rankOf).sort((a, b) => a - b);

function byPreference(a: readonly AcceptedLicence[], b: readonly AcceptedLicence[]): number {
  const [ranksA, ranksB] = [ranksOf(a), ranksOf(b)];
  const differing = ranksA.findIndex((rank, at) => rank !== ranksB[at]);
  if (differing === -1) return ranksA.length - ranksB.length;
  return (ranksA[differing] ?? 0) - (ranksB[differing] ?? -1);
}

export function acceptedChoices(expression: string): (readonly AcceptedLicence[])[] {
  return choicesIn(expression)
    .filter((choice): choice is readonly AcceptedLicence[] => choice.every(isAccepted))
    .map((choice) => [...choice].sort((a, b) => rankOf(a) - rankOf(b)))
    .sort(byPreference);
}
