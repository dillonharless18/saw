import { invoke } from "@tauri-apps/api/core";

import { asksFirst, type NamedProject, type OpenedProject, type AskFirst, tauriBridge } from "../bridge";
import { mountSaw } from "../mountSaw";
import { claudeAskingAsKept } from "../model/askingAsKept";
import { createCheckProvider, requestsBridge } from "./checkCopy";
import type { PictureSize } from "./checkRun";
import { oneLife, type PageMaker, PLAN, type RequestsCore, type RequestsPage } from "./requestsRun";
import { START_SONG } from "./songForRequests";

const CHAT_BOX = '[aria-label="Ask Claude"]';
const CLAUDE_WORKING = '[aria-label="Claude is working"]';
const ACCEPT = "Accept";

const core: RequestsCore = {
  key: () => invoke<string | null>("check_key"),
  plan: () => invoke<string | null>("check_read", { name: PLAN }),
  kept: () => invoke<string[]>("check_kept"),
  keep: (name, text) => invoke<void>("check_keep", { name, text }),
  writePage: (name, page) => invoke<void>("check_write_page", { name, page }),
  songs: () => invoke<string[]>("check_songs"),
  save: (name) => invoke<NamedProject>("check_save", { name }),
  keepPicture: (name) => invoke<PictureSize>("check_keep_picture", { name }),
  done: () => invoke<void>("check_done"),
};

async function openStart(): Promise<OpenedProject> {
  const opened = await invoke<OpenedProject | AskFirst | null>("check_open", { name: START_SONG });
  if (opened === null || asksFirst(opened)) throw new Error(`SAW Check could not open ${START_SONG}`);
  return opened;
}

function typedAndSent(words: string) {
  const box = document.querySelector<HTMLTextAreaElement>(CHAT_BOX);
  if (box === null) throw new Error("the chat box is not on the page");
  const setValue = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set;
  setValue?.call(box, words);
  box.dispatchEvent(new Event("input", { bubbles: true }));
  box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
}

function accepted(): boolean {
  const button = [...document.querySelectorAll<HTMLButtonElement>("button")].find((each) => each.textContent?.trim() === ACCEPT && !each.disabled);
  button?.click();
  return button !== undefined;
}

const page: RequestsPage = {
  isDrawn: () => document.querySelector(CHAT_BOX) !== null,
  busy: () => document.querySelector(CLAUDE_WORKING) !== null,
  send: typedAndSent,
  accept: accepted,
  reload: () => window.location.reload(),
};

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

function mountedFor(rootElement: HTMLElement): PageMaker["mount"] {
  return (key, createProvider, opensTheStart) => {
    const { bridge, show, opened } = requestsBridge(tauriBridge, { key, openStart: opensTheStart ? openStart : async () => null });
    mountSaw(rootElement, { bridge, createProvider });
    return { core, page, bridge, show, wait, now: () => performance.now(), opened };
  };
}

export function mountRequests(rootElement: HTMLElement) {
  const maker: PageMaker = {
    core,
    builtFrom: import.meta.env.VITE_SAW_COMMIT ?? "",
    claude: claudeAskingAsKept(tauriBridge),
    scripted: createCheckProvider,
    mount: mountedFor(rootElement),
  };
  void oneLife(maker).then((next) => {
    if (next === "reload") page.reload();
  });
}
