import { afterEach, beforeEach } from "vitest";

type Listener = EventListenerOrEventListenerObject | null;
type CaptureOptions = boolean | EventListenerOptions | undefined;

const captures = (options: CaptureOptions) => (typeof options === "boolean" ? options : (options?.capture ?? false));
const named = (type: string, capture: boolean) => (capture ? `${type} (capture)` : type);

interface Added {
  listener: Listener;
  type: string;
  capture: boolean;
}

const sameAs = (one: Added) => (other: Added) => other.listener === one.listener && other.type === one.type && other.capture === one.capture;

export interface WatchedListeners {
  startTest(): void;
  leftByThisTest(): string[];
}

export function watchListeners(target: EventTarget): WatchedListeners {
  let addedThisTest: Added[] = [];
  const add = target.addEventListener.bind(target);
  const remove = target.removeEventListener.bind(target);
  const forget = (gone: Added) => {
    addedThisTest = addedThisTest.filter((each) => !sameAs(gone)(each));
  };
  target.addEventListener = (type: string, listener: Listener, options?: boolean | AddEventListenerOptions) => {
    const added = { listener, type, capture: captures(options) };
    const letGoByItself = typeof options === "object" && (options.once === true || options.signal?.aborted === true);
    if (!letGoByItself && !addedThisTest.some(sameAs(added))) addedThisTest.push(added);
    if (typeof options === "object") options.signal?.addEventListener("abort", () => forget(added), { once: true });
    add(type, listener, options);
  };
  target.removeEventListener = (type: string, listener: Listener, options?: CaptureOptions) => {
    forget({ listener, type, capture: captures(options) });
    remove(type, listener, options);
  };
  return {
    startTest: () => {
      addedThisTest = [];
    },
    leftByThisTest: () => addedThisTest.map((each) => named(each.type, each.capture)),
  };
}

export function failATestThatLeavesWindowListeners() {
  const watched = watchListeners(window);
  beforeEach(watched.startTest);
  afterEach(() => {
    const left = watched.leftByThisTest();
    if (left.length > 0) throw new Error(`This test left listeners on the window, which go on hearing the next tests' events: ${left.join(", ")}. Unmount what it mounted.`);
  });
}
