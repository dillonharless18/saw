import type { AcceptedLicence } from "./licenceChoice";

const plainly = (text: string) => text.toLowerCase().replaceAll(/[\s*#>/]+/g, " ").replaceAll(/[“”]/g, '"').replaceAll(/[‘’]/g, "'");

const has = (text: string, ...words: readonly string[]) => words.every((word) => text.includes(word));

const MIT_GRANT = "permission is hereby granted, free of charge";
const MIT_CONDITION = ["the above copyright notice and this permission notice", "shall be included in all copies or substantial portions"] as const;
const ISC_GRANT = "permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted";
const ISC_CONDITION = "provided that the above copyright notice and this permission notice appear in all copies";
const UNICODE = "unicode license v3";
const BSD_GRANT = "redistribution and use in source and binary forms";
const BSD_THIRD_CLAUSE = "endorse or promote products derived from this software";

const RECOGNISED: readonly { readonly licence: AcceptedLicence; readonly is: (text: string) => boolean }[] = [
  { licence: "MPL-2.0", is: (text) => has(text, "mozilla public license") && has(text, "version 2.0") && has(text, "1. definitions") },
  { licence: "Apache-2.0", is: (text) => has(text, "apache license", "version 2.0", "terms and conditions for use, reproduction, and distribution") },
  { licence: "Unicode-3.0", is: (text) => has(text, UNICODE) },
  { licence: "Unlicense", is: (text) => has(text, "this is free and unencumbered software released into the public domain") },
  { licence: "CC0-1.0", is: (text) => has(text, "cc0 1.0 universal") },
  { licence: "MIT", is: (text) => has(text, MIT_GRANT, ...MIT_CONDITION) },
  { licence: "MIT-0", is: (text) => has(text, MIT_GRANT) && !has(text, ...MIT_CONDITION) && !has(text, UNICODE) },
  { licence: "ISC", is: (text) => has(text, ISC_GRANT, ISC_CONDITION) },
  { licence: "0BSD", is: (text) => has(text, ISC_GRANT) && !has(text, ISC_CONDITION) },
  { licence: "BSD-3-Clause", is: (text) => has(text, BSD_GRANT, BSD_THIRD_CLAUSE) },
  { licence: "BSD-2-Clause", is: (text) => has(text, BSD_GRANT) && !has(text, BSD_THIRD_CLAUSE) },
  { licence: "Zlib", is: (text) => has(text, "provided 'as-is'", "this notice may not be removed or altered from any source distribution") },
];

export function licencesInText(text: string): AcceptedLicence[] {
  const plain = plainly(text);
  return RECOGNISED.filter(({ is }) => is(plain)).map(({ licence }) => licence);
}

export function licenceOfText(text: string): AcceptedLicence | null {
  const found = licencesInText(text);
  return found.length === 1 ? (found[0] ?? null) : null;
}
