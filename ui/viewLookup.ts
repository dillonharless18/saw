import type { Bridge, ProjectView, TrackId } from "./bridge";
import { messageOf } from "./errors";
import { isBars, isClipAtBar, whereTheClipIs, whereTheNotesAre, type ViewChange, type ViewToPlan } from "./viewChange";

type CoreLookups = Pick<Bridge, "clipAt" | "notesStartingIn">;

async function inTheCoresWords<Found>(asking: () => Promise<Found>): Promise<Found> {
  try {
    return await asking();
  } catch (refusal) {
    throw new Error(`nothing was changed: ${messageOf(refusal)}`);
  }
}

export async function viewToPlan(change: ViewChange, whole: ProjectView, showing: TrackId | null, core: CoreLookups): Promise<ViewToPlan> {
  const { select } = change;
  if (isClipAtBar(select)) {
    const { trackId, tick } = whereTheClipIs(change, whole, showing, select);
    const clip = await inTheCoresWords(() => core.clipAt(trackId, tick));
    return { ...change, select: { clip } };
  }
  if (isBars(select)) {
    const { trackId, ticks } = whereTheNotesAre(change, whole, showing, select);
    const notes = await inTheCoresWords(() => core.notesStartingIn(trackId, ticks.startTick, ticks.endTick));
    return { ...change, select: { bars: select, notes } };
  }
  return { ...change, select };
}
