import { describe, expect, it } from "vitest";

import { watchListeners } from "./listenersLeftBehind";

const nothing = () => {};

describe("the listeners a test leaves behind", () => {
  it("names each one a test added and did not remove", () => {
    const target = new EventTarget();
    const watched = watchListeners(target);

    watched.startTest();
    target.addEventListener("keydown", nothing);
    target.addEventListener("mouseup", nothing, true);

    expect(watched.leftByThisTest()).toEqual(["keydown", "mouseup (capture)"]);
  });

  it("is satisfied by a removal that matches the type and capture", () => {
    const target = new EventTarget();
    const watched = watchListeners(target);

    watched.startTest();
    target.addEventListener("keydown", nothing, true);
    target.addEventListener("keydown", nothing);
    target.removeEventListener("keydown", nothing, { capture: true });

    expect(watched.leftByThisTest()).toEqual(["keydown"]);
  });

  it("leaves out a listener the target lets go of by itself, after one event or when its signal aborts", () => {
    const target = new EventTarget();
    const watched = watchListeners(target);
    const leaving = new AbortController();

    watched.startTest();
    target.addEventListener("keydown", nothing, { once: true });
    target.addEventListener("mouseup", nothing, { signal: leaving.signal });
    target.dispatchEvent(new Event("keydown"));
    leaving.abort();

    expect(watched.leftByThisTest()).toEqual([]);
  });

  it("names a listener whose signal has not aborted", () => {
    const target = new EventTarget();
    const watched = watchListeners(target);

    watched.startTest();
    target.addEventListener("mouseup", nothing, { signal: new AbortController().signal });

    expect(watched.leftByThisTest()).toEqual(["mouseup"]);
  });

  it("leaves out listeners added before the test began", () => {
    const target = new EventTarget();
    const watched = watchListeners(target);
    target.addEventListener("resize", nothing);

    watched.startTest();

    expect(watched.leftByThisTest()).toEqual([]);
  });

  it("still lets the listeners hear their events", () => {
    const target = new EventTarget();
    watchListeners(target);
    const heard: string[] = [];
    const listener = (event: Event) => heard.push(event.type);

    target.addEventListener("keydown", listener);
    target.dispatchEvent(new Event("keydown"));
    target.removeEventListener("keydown", listener);
    target.dispatchEvent(new Event("keydown"));

    expect(heard).toEqual(["keydown"]);
  });
});
