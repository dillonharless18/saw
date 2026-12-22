import type { LensPreview } from "./lensPreview";
import { lensBlock, type Lens } from "./lenses";
import type { ModelRequest } from "./provider";

export const MOST_CHANGES_LISTED = 6;

export const LENS_CHANGES_SYSTEM =
  "You preview, for a songwriting app, what a genre lens would change in the user's song if they picked it. You change nothing. " +
  `Read the project, the lens and what the app measured, then answer only with a list of at most ${MOST_CHANGES_LISTED} short lines, ` +
  'each starting with "- ": what you would suggest changing in this song under the lens, most important first, naming the track or bars each is about.';

const previewLines = ({ voiceLeading, schemata, tempoAndFeel }: LensPreview): string => [...voiceLeading, schemata, ...tempoAndFeel].map((line) => `- ${line}`).join("\n");

export function lensChangesRequest(context: string, lens: Lens, preview: LensPreview): ModelRequest {
  const text =
    `<project_context>\n${context.trim()}\n</project_context>\n\n${lensBlock(lens)}\n\n` +
    `What the app worked out from the song under this lens:\n${previewLines(preview)}\n\n` +
    "What would you change in this song under this lens?";
  return { system: LENS_CHANGES_SYSTEM, messages: [{ role: "user", text }], tools: [] };
}

const LISTED = /^\s*(?:[-*•]|\d+[.)])\s+(.*\S)\s*$/;

export function lensChangesWorded(name: string, answer: string): string {
  const listed = answer.split("\n").flatMap((line) => LISTED.exec(line)?.[1] ?? []);
  const lines = listed.length > 0 ? listed.slice(0, MOST_CHANGES_LISTED).map((line) => `- ${line}`) : [answer.trim()];
  return [`What ${name} would change, as Claude reads your song (nothing has changed):`, ...lines].join("\n");
}
