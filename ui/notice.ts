import type { PluginStopped } from "./bridge";
import type { ListAction } from "./model/wordStress/listHealth";

export type NoticeFrom = string;

export type NoticeAction =
  | { readonly type: "teach" }
  | { readonly type: "showInFinder"; readonly path: string }
  | { readonly type: "restart"; readonly stopped: PluginStopped }
  | { readonly type: "wordStressList"; readonly action: ListAction };

export interface Notice {
  readonly from: NoticeFrom;
  readonly words: string;
  readonly action?: NoticeAction;
}

export type NoticeEvent =
  | { readonly type: "said"; readonly notice: Notice }
  | { readonly type: "saidIfQuiet"; readonly notice: Notice }
  | { readonly type: "saidInPlaceOfOwn"; readonly notice: Notice }
  | { readonly type: "joined"; readonly notice: Notice }
  | { readonly type: "cleared"; readonly from: readonly NoticeFrom[] }
  | { readonly type: "letGo"; readonly from: NoticeFrom; readonly to: NoticeFrom }
  | { readonly type: "emptied" };

export type Tell = (event: NoticeEvent) => void;

export const refusal = (heading: string): NoticeFrom => `refused: ${heading}`;

const noticeOf = (from: NoticeFrom, words: string, action?: NoticeAction): Notice => (action ? { from, words, action } : { from, words });

export const said = (from: NoticeFrom, words: string, action?: NoticeAction): NoticeEvent => ({ type: "said", notice: noticeOf(from, words, action) });

export const saidIfQuiet = (from: NoticeFrom, words: string): NoticeEvent => ({ type: "saidIfQuiet", notice: noticeOf(from, words) });

export const saidInPlaceOfOwn = (from: NoticeFrom, words: string): NoticeEvent => ({ type: "saidInPlaceOfOwn", notice: noticeOf(from, words) });

export const joined = (from: NoticeFrom, words: string): NoticeEvent => ({ type: "joined", notice: noticeOf(from, words) });

export const cleared = (...from: NoticeFrom[]): NoticeEvent => ({ type: "cleared", from });

export const letGo = (from: NoticeFrom, to: NoticeFrom): NoticeEvent => ({ type: "letGo", from, to });

export const emptied: NoticeEvent = { type: "emptied" };

const isFrom = (now: Notice | null, from: NoticeFrom): boolean => now?.from === from;

export function noticeAfter(now: Notice | null, event: NoticeEvent): Notice | null {
  switch (event.type) {
    case "said":
      return event.notice;
    case "saidIfQuiet":
      return now ?? event.notice;
    case "saidInPlaceOfOwn":
      return isFrom(now, event.notice.from) ? event.notice : now;
    case "joined":
      return now === null ? event.notice : { from: event.notice.from, words: `${now.words} ${event.notice.words}` };
    case "cleared":
      return now !== null && event.from.includes(now.from) ? null : now;
    case "letGo":
      return now !== null && isFrom(now, event.from) ? { from: event.to, words: now.words } : now;
    case "emptied":
      return null;
  }
}
