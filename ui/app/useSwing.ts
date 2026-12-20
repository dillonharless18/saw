import { useEffect, useState } from "react";

import type { EditCommand, NoteRef, Tick } from "../bridge";
import { FIRST_SWING_PERCENT, swingCommand } from "../pianoRoll/swing";

export interface SwingShell {
  readonly selection: readonly NoteRef[];
  readonly grid: Tick;
  readonly edit: (command: EditCommand) => void;
}

export function useSwing({ selection, grid, edit }: SwingShell) {
  const [open, setOpen] = useState(false);
  const [percent, setPercent] = useState(FIRST_SWING_PERCENT);
  const anySelected = selection.length > 0;
  useEffect(() => {
    if (!anySelected) setOpen(false);
  }, [anySelected]);

  const swing = (chosen: number) => {
    setPercent(chosen);
    setOpen(false);
    const command = swingCommand(selection, grid, chosen);
    if (command) edit(command);
  };

  return { shown: open && anySelected, percent, openSwing: () => setOpen(true), swing, closeSwing: () => setOpen(false) };
}
