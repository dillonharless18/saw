import { useEffect, useRef } from "react";

import type { Bridge, FileMenuItem } from "../bridge";

export function useFileMenu(bridge: Bridge, answers: boolean, choices: Record<FileMenuItem, () => void>, revertTo: (backup: string) => void) {
  const chooseFromFileMenu = useRef((_item: FileMenuItem) => {});
  chooseFromFileMenu.current = (item) => {
    if (!answers) return;
    choices[item]?.();
  };
  const chooseABackup = useRef((_backup: string) => {});
  chooseABackup.current = (backup) => {
    if (answers) revertTo(backup);
  };
  useEffect(() => bridge.onFileMenu((item) => chooseFromFileMenu.current(item)), [bridge]);
  useEffect(() => bridge.onRevertTo((backup) => chooseABackup.current(backup)), [bridge]);
}
