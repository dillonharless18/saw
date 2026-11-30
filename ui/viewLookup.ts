import type { Bridge, ClipId, ProjectView, TrackId } from "./bridge";
import { messageOf } from "./errors";
import { isClipAtBar, whereTheClipIs, type ClipToFind, type ViewChange, type ViewToPlan } from "./viewChange";

async function clipFound({ trackId, tick }: ClipToFind, clipAt: Bridge["clipAt"]): Promise<ClipId> {
  try {
    return await clipAt(trackId, tick);
  } catch (refusal) {
    throw new Error(`nothing was changed: ${messageOf(refusal)}`);
  }
}

export async function viewToPlan(
  change: ViewChange,
  whole: ProjectView,
  showing: TrackId | null,
  clipAt: Bridge["clipAt"],
): Promise<ViewToPlan> {
  const { select } = change;
  if (!isClipAtBar(select)) return { ...change, select };
  const clip = await clipFound(whereTheClipIs(change, whole, showing, select), clipAt);
  return { ...change, select: { clip } };
}
