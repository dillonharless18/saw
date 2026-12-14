export interface TrackHeads {
  pan: boolean;
  send: boolean;
  notesBehind: boolean;
}

export type TrackHeadsAsked = { [part in keyof TrackHeads]: boolean | null };

export const TRACK_HEADS_ALL_SHOWN: TrackHeads = { pan: true, send: true, notesBehind: true };

export type TrackHeadPart = keyof TrackHeads;

export const flippedPart = (heads: TrackHeads, part: TrackHeadPart): TrackHeads => ({ ...heads, [part]: !heads[part] });

export function trackHeadsAfter(now: TrackHeads, asked: TrackHeadsAsked): TrackHeads {
  return {
    pan: asked.pan ?? now.pan,
    send: asked.send ?? now.send,
    notesBehind: asked.notesBehind ?? now.notesBehind,
  };
}

const PART_WORDS: { [part in keyof TrackHeads]: string } = {
  pan: "pan knob",
  send: "reverb send knob",
  notesBehind: "notes-behind switches",
};

const PARTS = Object.keys(PART_WORDS) as (keyof TrackHeads)[];

const listed = (words: readonly string[]) =>
  words.length === 1 ? words[0] : `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}`;

function partsSetTo(asked: TrackHeadsAsked, shown: boolean): string[] {
  const parts = PARTS.filter((part) => asked[part] === shown).map((part) => PART_WORDS[part]);
  return parts.length === 0 ? [] : [`${shown ? "shows" : "hides"} its ${listed(parts)}`];
}

export function trackHeadsAskedInWords(asked: TrackHeadsAsked): string | null {
  const told = [...partsSetTo(asked, true), ...partsSetTo(asked, false)];
  return told.length === 0 ? null : `Each track head ${told.join(" and ")}, saved with the project and not an undo step`;
}
