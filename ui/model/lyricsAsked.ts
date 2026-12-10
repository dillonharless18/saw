import type { Lyrics, LyricsSection } from "../bridge";
import type { Checked } from "./toolRequests";

const refused = (why: string) => ({ refusal: `INVALID_INPUT: ${why}` });

const isText = (value: unknown): value is string => typeof value === "string";

const isListOfText = (value: unknown): value is string[] => Array.isArray(value) && value.every(isText);

const fieldsOf = (value: unknown) => (typeof value === "object" && value !== null ? (value as Record<string, unknown>) : {});

function sectionAsked(value: unknown): LyricsSection | null {
  const { name, lines } = fieldsOf(value);
  return isText(name) && isListOfText(lines) ? { name, lines: [...lines] } : null;
}

const hasWords = (sections: readonly LyricsSection[]) => sections.some((section) => section.lines.some((line) => line.trim() !== ""));

export function lyricsAsked(input: unknown): Checked<Lyrics> {
  const { title, sections } = fieldsOf(input);
  if (!isText(title)) return refused("title must be text.");
  if (!Array.isArray(sections)) return refused("sections must be a list of sections, each with a name and its lines.");
  const asked = sections.map(sectionAsked);
  if (asked.some((section) => section === null)) return refused("each section needs a name (text) and lines (a list of text).");
  const named = asked as LyricsSection[];
  if (!hasWords(named)) return refused("the lyrics have no words: give at least one section with a line in it.");
  return { request: { title, sections: named } };
}
