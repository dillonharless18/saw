import { invoke } from "@tauri-apps/api/core";

import { tauriBridge } from "../bridge";
import { mountSaw } from "../mountSaw";
import { checkBridge, createCheckProvider, launchRun } from "./checkCopy";

const CHAT_BOX = '[aria-label="Ask Claude"]';

export function mountCheck(rootElement: HTMLElement) {
  mountSaw(rootElement, { bridge: checkBridge(tauriBridge), createProvider: createCheckProvider });
  void launchRun({
    isDrawn: () => document.querySelector(CHAT_BOX) !== null,
    keepPicture: (name) => invoke<void>("check_keep_picture", { name }),
    done: () => invoke<void>("check_done"),
    wait: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
  }).then((run) => console.info("SAW Check launch run", run));
}
