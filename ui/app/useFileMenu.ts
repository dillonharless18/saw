import { useEffect, useRef } from "react";

import type { Bridge, FileMenuItem } from "../bridge";

export function useFileMenu(bridge: Bridge, answers: boolean, choices: Record<FileMenuItem, () => void>) {
  const chooseFromFileMenu = useRef((_item: FileMenuItem) => {});
  chooseFromFileMenu.current = (item) => {
    if (!answers) return;
    choices[item]?.();
  };
  useEffect(() => bridge.onFileMenu((item) => chooseFromFileMenu.current(item)), [bridge]);
}
