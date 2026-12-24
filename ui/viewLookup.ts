import type { Bridge, ProjectView, TrackId } from "./bridge";
import { messageOf } from "./errors";
import { coloursAsked, themeChecked, type ColoursChanged } from "./themes/coloursByClaude";
import { GALLERY } from "./themes/gallery";
import { yoursInGallery } from "./themes/yours";
import { isBars, isClipAtBar, isNamedNotes, trackToFindNotesOn, trackToSelectBarsOn, whereTheClipIs, type ViewChange, type ViewToPlan } from "./viewChange";

type CoreLookups = Pick<Bridge, "clipAt" | "notesStartingIn" | "notesNamed" | "colourTheme" | "yourColourThemes">;

async function inTheCoresWords<Found>(asking: () => Promise<Found>): Promise<Found> {
  try {
    return await asking();
  } catch (refusal) {
    throw new Error(`nothing was changed: ${messageOf(refusal)}`);
  }
}

async function coloursToKeep(asked: string, core: CoreLookups): Promise<ColoursChanged> {
  const [before, yours] = await Promise.all([core.colourTheme(), core.yourColourThemes()]);
  const read = coloursAsked(asked, [...GALLERY, ...yoursInGallery(yours)], themeChecked);
  if (!read.ok) throw new Error(`nothing was changed: ${read.why}`);
  return { ...read.picked, before };
}

export async function viewToPlan(change: ViewChange, whole: ProjectView, showing: TrackId | null, core: CoreLookups): Promise<ViewToPlan> {
  const colours = change.colours === null ? null : await coloursToKeep(change.colours, core);
  const { select } = change;
  if (isClipAtBar(select)) {
    const { trackId, tick } = whereTheClipIs(change, whole, showing, select);
    const clip = await inTheCoresWords(() => core.clipAt(trackId, tick));
    return { ...change, colours, select: { clip } };
  }
  if (isBars(select)) {
    const trackId = trackToSelectBarsOn(change, whole, showing, select);
    const { startBar, startBeat, endBar, endBeat, pitches } = select;
    const notes = await inTheCoresWords(() => core.notesStartingIn(trackId, { startBar, startBeat, endBar, endBeat }, pitches));
    return { ...change, colours, select: { bars: select, notes } };
  }
  if (isNamedNotes(select)) {
    const trackId = trackToFindNotesOn(change, whole, showing);
    const foundByName = await inTheCoresWords(() => core.notesNamed(trackId, select.namedNotes));
    return { ...change, colours, select: { foundByName, how: select.how } };
  }
  return { ...change, colours, select };
}
