import type { CSSProperties } from "react";

import type { ColourToken, ColourTokens } from "../themes/tokens";

export type PictureColours = { of: "saws-own" } | { of: "a-colour-theme"; tokens: ColourTokens | null };

const filled = (token: ColourToken): CSSProperties => ({ fill: `var(${token})` });
const edged = (token: ColourToken): CSSProperties => ({ fill: "none", stroke: `var(${token})` });
const lit = (token: ColourToken, share: number): CSSProperties => ({ fill: `var(${token})`, fillOpacity: share, stroke: `var(${token})` });

const LIT_SHARE = 0.22;
const PROPOSED_SHARE = 0.4;
const WIDTH = 96;
const HEIGHT = 60;
const TOOLBAR = 9;
const TRACK_LIST = 24;
const CHAT_FROM = 74;
const ROW = 6.4;
const ROWS = 8;
const BAR = 12.5;
const TRACKS: readonly { token: ColourToken; showing: boolean }[] = [
  { token: "--track-blue", showing: false },
  { token: "--track-orange", showing: false },
  { token: "--track-green", showing: true },
  { token: "--track-purple", showing: false },
];
const TRACK_HEAD = 11;
const NOTES: readonly { row: number; from: number; long: number; token: ColourToken }[] = [
  { row: 5, from: 1, long: 10, token: "--note" },
  { row: 3, from: 6, long: 8, token: "--note" },
  { row: 6, from: 12, long: 9, token: "--note" },
  { row: 4, from: 16, long: 9, token: "--note-selected" },
  { row: 2, from: 25, long: 10, token: "--note-selected" },
  { row: 6, from: 27, long: 8, token: "--note" },
];
const PROPOSED: readonly { row: number; from: number; long: number }[] = [
  { row: 1, from: 37, long: 9 },
  { row: 4, from: 39, long: 10 },
];
const PLAYHEAD = 23;

const rowTop = (row: number) => TOOLBAR + 0.5 + row * ROW;

function Drawing() {
  return (
    <>
      <rect width={WIDTH} height={HEIGHT} style={filled("--bg")} />
      <rect width={WIDTH} height={TOOLBAR} style={filled("--surface")} />
      <rect x={3} y={2.5} width={13} height={4} rx={1.2} style={filled("--accent")} />
      <rect x={19} y={2.5} width={9} height={4} rx={1.2} strokeWidth={0.6} style={edged("--border")} />
      <rect x={30} y={2.5} width={9} height={4} rx={1.2} strokeWidth={0.6} style={lit("--accent", LIT_SHARE)} />
      <rect x={41} y={2.5} width={9} height={4} rx={1.2} strokeWidth={0.6} style={edged("--border")} />
      <rect y={TOOLBAR} width={TRACK_LIST} height={HEIGHT - TOOLBAR} style={filled("--surface")} />
      {TRACKS.map(({ token, showing }, place) => {
        const top = TOOLBAR + 2 + place * (TRACK_HEAD + 1.5);
        return (
          <g key={token}>
            <rect y={top} width={1.6} height={TRACK_HEAD} style={filled(token)} />
            <rect x={4} y={top + 1} width={13} height={3.6} rx={1} strokeWidth={0.6} style={showing ? lit("--accent", LIT_SHARE) : edged("--border")} />
            <rect x={4} y={top + 7.2} width={15} height={0.9} rx={0.45} style={filled("--accent")} />
          </g>
        );
      })}
      {Array.from({ length: ROWS }, (_, row) => (
        <rect key={row} x={TRACK_LIST} y={rowTop(row)} width={CHAT_FROM - TRACK_LIST} height={ROW} style={filled(row % 3 === 1 ? "--key-black" : "--key-white")} />
      ))}
      {[1, 2, 3].map((bar) => (
        <rect key={bar} x={TRACK_LIST + bar * BAR} y={TOOLBAR} width={0.4} height={HEIGHT - TOOLBAR} style={filled("--grid-bar-line")} />
      ))}
      {NOTES.map(({ row, from, long, token }) => (
        <rect key={`${row}-${from}`} x={TRACK_LIST + from} y={rowTop(row) + 0.6} width={long} height={ROW - 1.2} rx={0.8} style={filled(token)} />
      ))}
      {PROPOSED.map(({ row, from, long }) => (
        <rect key={`${row}-${from}`} x={TRACK_LIST + from} y={rowTop(row) + 0.6} width={long} height={ROW - 1.2} rx={0.8} strokeWidth={0.7} style={lit("--note-proposed", PROPOSED_SHARE)} />
      ))}
      <rect x={TRACK_LIST + PLAYHEAD} y={TOOLBAR} width={0.7} height={HEIGHT - TOOLBAR} style={filled("--playhead")} />
      <rect x={CHAT_FROM} y={TOOLBAR} width={WIDTH - CHAT_FROM} height={HEIGHT - TOOLBAR} style={filled("--surface")} />
      <rect y={TOOLBAR} width={WIDTH} height={0.5} style={filled("--divider")} />
      <rect x={TRACK_LIST} y={TOOLBAR} width={0.5} height={HEIGHT - TOOLBAR} style={filled("--divider")} />
      <rect x={CHAT_FROM} y={TOOLBAR} width={0.5} height={HEIGHT - TOOLBAR} style={filled("--divider")} />
      <rect x={77} y={13} width={15} height={1.4} rx={0.7} style={filled("--text")} />
      <rect x={77} y={16.5} width={11} height={1.4} rx={0.7} style={filled("--text-muted")} />
      <rect x={77} y={20} width={13} height={1.4} rx={0.7} style={filled("--text-muted")} />
      <rect x={77} y={26} width={16} height={11} rx={1.2} style={filled("--surface-raised")} />
      <rect x={77} y={26} width={1.3} height={11} style={filled("--note-proposed")} />
      <rect x={80} y={28.5} width={10} height={1.4} rx={0.7} style={filled("--text")} />
      <rect x={80} y={32} width={6.5} height={3} rx={1} style={filled("--accent")} />
      <rect x={77} y={40} width={16} height={6} rx={1.2} style={filled("--surface-raised")} />
      <rect x={77} y={40} width={1.3} height={6} style={filled("--card-accepted")} />
      <rect x={80} y={42.3} width={9} height={1.4} rx={0.7} style={filled("--text-muted")} />
      <rect x={77} y={51} width={16} height={5.5} rx={1.2} strokeWidth={0.6} style={edged("--border")} />
    </>
  );
}

export function ColourThemePicture({ colours }: { colours: PictureColours }) {
  const own = colours.of === "saws-own";
  const tokens = own ? null : colours.tokens;
  const drawn = own || tokens !== null;
  return (
    <svg
      className={own ? "colour-theme-picture saws-own-colours" : "colour-theme-picture"}
      style={tokens === null ? undefined : (tokens as CSSProperties)}
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      aria-hidden="true"
      focusable="false"
    >
      {drawn && <Drawing />}
    </svg>
  );
}
