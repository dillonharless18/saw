import type { LensBlend, ProjectLens, SavedLensesRead } from "../bridge";
import { BLEND_ID, LENSES, lensOf, type Lens } from "./lenses";
import { lensFound, type LensFound, type LensSought, type WordsSought } from "./lensSearch";
import { isInUse, savedCopy } from "./savedLenses";

export interface Found<Item> {
  item: Item;
  found: LensFound;
}

export type YoursAt = "before built-in" | "after built-in" | "hidden";

export interface LensPanelShown {
  unsavedBlend: Found<Lens> | null;
  yours: Found<LensBlend>[];
  yoursAt: YoursAt;
  builtIn: Found<Lens>[];
  nothingFound: boolean;
}

const foundAmong = <Item>(items: readonly Item[], sought: WordsSought | null, asSought: (item: Item) => LensSought): Found<Item>[] =>
  items.flatMap((item) => {
    const found = lensFound(asSought(item), sought);
    return found === null ? [] : [{ item, found }];
  });

export const savedRead = (lens: LensBlend): Lens | null => {
  const copy = savedCopy(lens);
  return copy === null ? null : lensOf(copy);
};

const savedSought = (lens: LensBlend): LensSought => savedRead(lens) ?? { name: lens.name, parts: [] };

function unsavedBlendOf(picked: ProjectLens, saved: SavedLensesRead): Lens | null {
  const now = lensOf(picked);
  return now?.id === BLEND_ID && !saved.lenses.some((lens) => isInUse(picked, lens)) ? now : null;
}

function yoursAt(saved: SavedLensesRead, sought: WordsSought | null, yoursFound: number, said: boolean): YoursAt {
  const anySaved = saved.lenses.length > 0 || saved.trouble !== null;
  if (sought !== null && yoursFound === 0 && saved.trouble === null && !said) return "hidden";
  return anySaved ? "before built-in" : "after built-in";
}

export function lensPanelShown(picked: ProjectLens, saved: SavedLensesRead, said: boolean, sought: WordsSought | null): LensPanelShown {
  const blend = unsavedBlendOf(picked, saved);
  const unsavedBlend = blend === null ? null : (foundAmong([blend], sought, (lens) => lens)[0] ?? null);
  const yours = foundAmong(saved.lenses, sought, savedSought);
  const builtIn = foundAmong(LENSES, sought, (lens) => lens);
  return {
    unsavedBlend,
    yours,
    yoursAt: yoursAt(saved, sought, yours.length, said),
    builtIn,
    nothingFound: sought !== null && unsavedBlend === null && yours.length === 0 && builtIn.length === 0,
  };
}
