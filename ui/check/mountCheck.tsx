import { invoke } from "@tauri-apps/api/core";

import { tauriBridge } from "../bridge";
import { mountSaw } from "../mountSaw";
import { checkBridge, createCheckProvider } from "./checkCopy";
import { type CheckCore, type CheckPage, failureOf, playScript } from "./checkRun";
import { REQUESTS_SCRIPT } from "./requestsRun";
import { SCRIPTS } from "./scripts";

const CHAT_BOX = '[aria-label="Ask Claude"]';
const CHAT_TABLES = ".chat-messages table";

const core: CheckCore = {
  script: () => invoke<string>("check_script"),
  keepPicture: (name) => invoke("check_keep_picture", { name }),
  writeReport: (report) => invoke<void>("check_write_report", { report }),
  save: (name) => invoke("check_save", { name }),
  open: (name) => invoke("check_open", { name }),
  songs: () => invoke<string[]>("check_songs"),
  exportMeasured: (name, includeSilent) => invoke("check_export", { name, includeSilent }),
  done: () => invoke<void>("check_done"),
};

function chatBox(): HTMLTextAreaElement {
  const box = document.querySelector<HTMLTextAreaElement>(CHAT_BOX);
  if (box === null) throw new Error("the chat box is not on the page");
  return box;
}

function typedAndSent(box: HTMLTextAreaElement, words: string) {
  const setValue = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set;
  setValue?.call(box, words);
  box.dispatchEvent(new Event("input", { bubbles: true }));
  box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
}

const page: CheckPage = {
  isDrawn: () => document.querySelector(CHAT_BOX) !== null,
  sizes: () => ({
    innerWidth: window.innerWidth,
    innerHeight: window.innerHeight,
    pageWidth: document.documentElement.clientWidth,
    pageHeight: document.documentElement.clientHeight,
    drawnHeight: Math.round(document.body.getBoundingClientRect().height),
    pixelRatio: window.devicePixelRatio,
  }),
  send: (words) => typedAndSent(chatBox(), words),
  tablesInChat: () => document.querySelectorAll(CHAT_TABLES).length,
};

function mountTheScript(rootElement: HTMLElement) {
  const { bridge, show } = checkBridge(tauriBridge);
  mountSaw(rootElement, { bridge, createProvider: createCheckProvider });
  playScript(
    {
      core,
      page,
      bridge,
      show,
      wait: (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
      outOfTime: (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error(`not done within ${ms / 1000} s`)), ms)),
      now: () => performance.now(),
      builtFrom: import.meta.env.VITE_SAW_COMMIT ?? "",
    },
    SCRIPTS,
  ).then(
    (report) => console.info("SAW Check", report.passed ? "passed" : "failed", report.failure ?? ""),
    (error: unknown) => console.error("SAW Check could not finish", failureOf(error)),
  );
}

export function mountCheck(rootElement: HTMLElement) {
  core.script().then(
    (script) => (script === REQUESTS_SCRIPT ? void import("./mountRequests").then(({ mountRequests }) => mountRequests(rootElement)) : mountTheScript(rootElement)),
    () => mountTheScript(rootElement),
  );
}
