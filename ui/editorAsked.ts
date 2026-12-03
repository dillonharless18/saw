import { NOTHING_SELECTED, type EditorAnswer, type EditorAsk, type Selected, type TicksInView, type TrackId } from "./bridge";
import { messageOf } from "./errors";
import { NO_VIEW_CHANGE, type ViewChange, type ViewChanged } from "./viewChange";

export interface OnScreen {
  selected: Selected;
  showing: TrackId | null;
  inView: TicksInView | null;
}

export const NOTHING_ON_SCREEN: OnScreen = { selected: NOTHING_SELECTED, showing: null, inView: null };

export const seenAnswer = ({ selected, showing, inView }: OnScreen): EditorAnswer => ({
  type: "seen",
  selected,
  showing,
  inView: inView === null ? null : { startTick: Math.max(0, Math.round(inView.startTick)), endTick: Math.max(0, Math.round(inView.endTick)) },
});

export async function shownAnswer(
  change: Readonly<Record<string, unknown>>,
  show: (change: ViewChange) => Promise<ViewChanged>,
): Promise<EditorAnswer> {
  try {
    const { done } = await show({ ...NO_VIEW_CHANGE, ...change });
    return { type: "shown", done };
  } catch (error) {
    return { type: "refused", words: messageOf(error) };
  }
}

export const answerTo = (
  ask: EditorAsk,
  onScreen: () => OnScreen,
  show: (change: ViewChange) => Promise<ViewChanged>,
): Promise<EditorAnswer> => (ask.type === "seen" ? Promise.resolve(seenAnswer(onScreen())) : shownAnswer(ask.change, show));
