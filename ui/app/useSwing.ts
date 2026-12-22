import { useEffect, useState } from "react";

import type { EditCommand, NoteRef, Tick } from "../bridge";
import { FIRST_SWING_PERCENT, swingCommand, swingStart, type ToneSwingKept } from "../pianoRoll/swing";

export interface SwingShell {
  readonly selection: readonly NoteRef[];
  readonly grid: Tick;
  readonly tone: ToneSwingKept | null;
  readonly edit: (command: EditCommand) => void;
}

export function useSwing({ selection, grid, tone, edit }: SwingShell) {
  const [open, setOpen] = useState(false);
  const [lastUsed, setLastUsed] = useState(FIRST_SWING_PERCENT);
  const anySelected = selection.length > 0;
  useEffect(() => {
    if (!anySelected) setOpen(false);
  }, [anySelected]);

  const swing = (chosen: number) => {
    setLastUsed(chosen);
    setOpen(false);
    const command = swingCommand(selection, grid, chosen);
    if (command) edit(command);
  };

  return { shown: open && anySelected, percent: swingStart(tone, lastUsed), openSwing: () => setOpen(true), swing, closeSwing: () => setOpen(false) };
}
