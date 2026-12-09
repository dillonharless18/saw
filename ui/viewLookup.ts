import type { Bridge, ProjectView, TrackId } from "./bridge";
import { messageOf } from "./errors";
import { isBars, isClipAtBar, isNamedNotes, trackToFindNotesOn, trackToSelectBarsOn, whereTheClipIs, type ViewChange, type ViewToPlan } from "./viewChange";

type CoreLookups = Pick<Bridge, "clipAt" | "notesStartingIn" | "notesNamed">;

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
    const trackId = trackToSelectBarsOn(change, whole, showing, select);
    const { startBar, startBeat, endBar, endBeat, pitches } = select;
    const notes = await inTheCoresWords(() => core.notesStartingIn(trackId, { startBar, startBeat, endBar, endBeat }, pitches));
    return { ...change, select: { bars: select, notes } };
  }
  if (isNamedNotes(select)) {
    const trackId = trackToFindNotesOn(change, whole, showing);
    const foundByName = await inTheCoresWords(() => core.notesNamed(trackId, select.namedNotes));
    return { ...change, select: { foundByName, how: select.how } };
  }
  return { ...change, select };
}
