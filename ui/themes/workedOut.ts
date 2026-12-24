import { colourThemeLine, type ColourTheme } from "./colourTheme";
import { coloursOf, type WorkedOut } from "./coloursOf";
import type { Side } from "./tokens";

const keptInMemory = new Map<string, WorkedOut>();

const keptUnder = (theme: ColourTheme, side: Side) => `${colourThemeLine(theme)} ${side}`;

export const alreadyWorkedOut = (theme: ColourTheme, side: Side): WorkedOut | null => keptInMemory.get(keptUnder(theme, side)) ?? null;

export function workedOutOnce(theme: ColourTheme, side: Side): WorkedOut {
  const already = alreadyWorkedOut(theme, side);
  if (already !== null) return already;
  const worked = coloursOf(theme, side);
  keptInMemory.set(keptUnder(theme, side), worked);
  return worked;
}

export interface ToWorkOut {
  theme: ColourTheme;
  side: Side;
}

export const stillToWorkOut = (themes: readonly ColourTheme[], sidesInOrder: readonly Side[]): ToWorkOut[] =>
  sidesInOrder.flatMap((side) => themes.filter((theme) => alreadyWorkedOut(theme, side) === null).map((theme) => ({ theme, side })));
