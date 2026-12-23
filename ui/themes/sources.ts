import { APART, BOLDLY_READABLE, EASILY_READABLE, KEPT_CLEAR_DEGREES, PLAINLY_APART } from "./yardsticks";

export interface Source {
  what: string;
  by: string;
  page: string;
  licence: string;
  inItsOwnWords: string;
  noticeToCarry: string | null;
}

export const SOURCES: readonly Source[] = [
  {
    what: "Oklab and OKLCH: the sums between a screen colour and lightness, colourfulness and hue",
    by: "Björn Ottosson",
    page: "https://bottosson.github.io/posts/oklab/",
    licence: "Public domain, or MIT for those who cannot use public domain software",
    inItsOwnWords: "The code is available in public domain, feel free to use it any way you please.",
    noticeToCarry: null,
  },
  {
    what: "Relative luminance and the contrast ratio, and the 4.5 to 1 and 3 to 1 lines of success criteria 1.4.3 and 1.4.11",
    by: "W3C, Web Content Accessibility Guidelines (WCAG) 2.2",
    page: "https://www.w3.org/TR/WCAG22/",
    licence: "W3C Document License (https://www.w3.org/copyright/document-license-2023/), which lets software use the document's material for any purpose and without fee, with the notice",
    inItsOwnWords: "anyone may prepare and distribute derivative works and portions of this document in software",
    noticeToCarry:
      "Copyright © 2023 W3C®. This software or document includes material copied from or derived from Web Content Accessibility Guidelines (WCAG) 2.2, https://www.w3.org/TR/WCAG22/.",
  },
  {
    what: "How a colour looks to protanopia and deuteranopia: the method of Viénot, Brettel and Mollon (1999) as one matrix each in linear RGB",
    by: "Nicolas Burrus, libDaltonLens",
    page: "https://github.com/DaltonLens/libDaltonLens",
    licence: "Public domain (the Unlicense)",
    inItsOwnWords: "This is free and unencumbered software released into the public domain.",
    noticeToCarry: null,
  },
];

export const SAWS_OWN_YARDSTICKS = [
  `how far apart two colours must look, colour-blind eyes included (${APART} in Oklab)`,
  `how far apart two colours must look to be plainly different (${PLAINLY_APART} in Oklab)`,
  `how many degrees of hue the accent keeps from the warning red and the proposal green, and a note from the proposal green (${KEPT_CLEAR_DEGREES})`,
  `how far words go for bolder contrast (${BOLDLY_READABLE} to 1, and ${EASILY_READABLE} to 1 for quiet words)`,
] as const;
