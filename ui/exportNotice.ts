import type { ExportFinished, ExportProgress } from "./bridge";
import { said, saidIfQuiet, saidInPlaceOfOwn, type NoticeEvent } from "./notice";

export const STILL_EXPORTING_AFTER_MS = 15_000;

const EXPORTING = "exporting";
const EXPORT_FINISHED = "export finished";

export interface ExportNotice {
  readonly news: number;
  readonly newsAtStart: number;
  readonly spoken: boolean;
  readonly startedSinceSpoken: boolean;
  readonly progress: ExportProgress | null;
  readonly longWhile: boolean;
  readonly timing: boolean;
}

export const EXPORT_AT_REST: ExportNotice = { news: 0, newsAtStart: 0, spoken: false, startedSinceSpoken: false, progress: null, longWhile: false, timing: false };

export type ExportEvent =
  | { readonly kind: "started" }
  | { readonly kind: "replied"; readonly exporting: string | null }
  | { readonly kind: "progress"; readonly told: ExportProgress }
  | { readonly kind: "longWhile" }
  | { readonly kind: "finished"; readonly ended: ExportFinished };

export interface ExportAction {
  readonly tell: NoticeEvent | null;
  readonly timer: "start" | "stop" | "leave";
}

export interface ExportStep {
  readonly next: ExportNotice;
  readonly action: ExportAction;
}

const leadsTo = (next: ExportNotice, tell: NoticeEvent | null = null, timer: ExportAction["timer"] = "leave"): ExportStep => ({ next, action: { tell, timer } });

export function exportStep(state: ExportNotice, event: ExportEvent): ExportStep {
  switch (event.kind) {
    case "started":
      return leadsTo({ ...state, newsAtStart: state.news, startedSinceSpoken: true });
    case "replied":
      return replied(state, event);
    case "progress":
      return timed(shownProgress({ ...state, news: state.news + 1, progress: event.told }));
    case "longWhile":
      return shownProgress({ ...state, longWhile: true });
    case "finished":
      return leadsTo(
        { ...state, news: state.news + 1, spoken: false, startedSinceSpoken: false, progress: null, longWhile: false, timing: false },
        finishedNotice(event.ended),
        "stop",
      );
  }
}

function replied(state: ExportNotice, { exporting }: Extract<ExportEvent, { kind: "replied" }>): ExportStep {
  if (exporting === null) return leadsTo({ ...state, startedSinceSpoken: false });
  if (state.news !== state.newsAtStart) return leadsTo(state);
  return timed(shown(state, exporting));
}

function shownProgress(state: ExportNotice): ExportStep {
  if (state.progress === null) return leadsTo(state);
  return shown(state, state.longWhile ? state.progress.still : state.progress.now);
}

function shown(state: ExportNotice, words: string): ExportStep {
  return leadsTo({ ...state, spoken: true, startedSinceSpoken: false }, wordsShown(state, words));
}

function wordsShown({ spoken, startedSinceSpoken }: ExportNotice, words: string): NoticeEvent {
  if (startedSinceSpoken) return said(EXPORTING, words);
  return spoken ? saidInPlaceOfOwn(EXPORTING, words) : saidIfQuiet(EXPORTING, words);
}

const timed = ({ next, action }: ExportStep): ExportStep =>
  next.timing ? { next, action } : { next: { ...next, timing: true }, action: { ...action, timer: "start" } };

const finishedNotice = ({ words, inFinder }: ExportFinished): NoticeEvent =>
  inFinder === null ? said(EXPORT_FINISHED, words) : said(EXPORT_FINISHED, words, { type: "showInFinder", path: inFinder });
