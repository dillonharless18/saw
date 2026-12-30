import { useCallback, useState } from "react";

import type { Bridge } from "../bridge";
import { saidIfQuiet, type Tell } from "../notice";
import type { SaveFirstWhy } from "../SaveFirstDialog";
import { CLAUDE_IS_ANSWERING_WHILE_KEEPING } from "./keptVersions";
import { KeepVersionSheet } from "./KeepVersionSheet";
import { KeptVersionsPanel } from "./KeptVersionsPanel";

type Up = "keep" | "list" | null;

export interface KeptVersionsShell {
  readonly savedFirst: (why: SaveFirstWhy) => Promise<boolean>;
  readonly openVersion: (id: string) => void;
  readonly claudeBusy: boolean;
  readonly tell: Tell;
}

const KEEPING_WAITS = "keeping waits for claude";

export function useKeptVersions({ savedFirst, openVersion, claudeBusy, tell }: KeptVersionsShell) {
  const [up, setUp] = useState<Up>(null);
  const keepThisVersion = useCallback(() => {
    if (claudeBusy) return tell(saidIfQuiet(KEEPING_WAITS, CLAUDE_IS_ANSWERING_WHILE_KEEPING));
    void savedFirst("versions").then((saved) => saved && setUp("keep"));
  }, [savedFirst, claudeBusy, tell]);
  const showKeptVersions = useCallback(() => setUp("list"), []);
  const closed = useCallback(() => setUp(null), []);
  return { up, keepThisVersion, showKeptVersions, closed, openVersion };
}

export type KeptVersions = ReturnType<typeof useKeptVersions>;

export function KeptVersionsDialogs({ bridge, versions, saved }: { bridge: Bridge; versions: KeptVersions; saved: boolean }) {
  switch (versions.up) {
    case "keep":
      return <KeepVersionSheet onKeep={(name) => bridge.keepVersion(name)} onClose={versions.closed} />;
    case "list":
      return <KeptVersionsPanel bridge={bridge} saved={saved} onOpen={versions.openVersion} onClose={versions.closed} />;
    case null:
      return null;
  }
}
