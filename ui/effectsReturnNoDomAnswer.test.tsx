import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState, type ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AboutWindow } from "./about/AboutWindow";
import { BlendGrid } from "./chat/BlendGrid";
import { NOTHING_PICKED } from "./model/blendGrid";
import { SetPointValue } from "./pianoRoll/PointMenu";
import { PaneList } from "./settings/PaneList";
import { SETTINGS_PANES, type SettingsPane } from "./settings/settingsPanes";
import { answersWithAPromise } from "./testing/domCallAnswers";
import { CustomizeToolbar } from "./toolbar/CustomizeToolbar";
import { NONE_HIDDEN } from "./toolbar/toolbarItems";
import { useMovedWindow } from "./useMovedWindow";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const nothing = () => {};
const [FIRST_PANE, SECOND_PANE] = SETTINGS_PANES;

function MovedWindow() {
  const { own } = useMovedWindow({ left: 0, top: 0 });
  return <section ref={own} role="dialog" aria-label="Moved" tabIndex={-1} />;
}

function PanesWithOnePicked() {
  const [picked, setPicked] = useState<SettingsPane>(FIRST_PANE);
  return <PaneList picked={picked} onPick={setPicked} raised={0} entryId={(pane) => `entry-${pane}`} panelId="panel" />;
}

const blendGrid = <BlendGrid picks={NOTHING_PICKED} projectNow={() => null} onAskClaude={nothing} onPicks={nothing} onUse={nothing} onSave={async () => true} />;
const setPointValue = <SetPointValue at={{ x: 0, y: 0 }} name="Set value" start={{ value: "0.5", position: "1.1.0" }} refusal={null} onSet={nothing} onClose={nothing} />;

describe("a DOM call that answers with a promise, as Chrome 159's scrollIntoView does", () => {
  it("lets the blend grid scroll into view and close", () => {
    const scrolled = answersWithAPromise(Element.prototype, "scrollIntoView");

    const { unmount } = render(blendGrid);

    expect(scrolled.mock.contexts).toEqual([screen.getByRole("region", { name: "Blend" })]);
    expect(scrolled).toHaveBeenCalledWith({ block: "nearest" });
    expect(unmount).not.toThrow();
  });

  const takingTheKeyboard: [string, ReactElement, string][] = [
    ["About SAW", <AboutWindow notices={[]} onClose={nothing} />, "About SAW"],
    ["Customize Toolbar", <CustomizeToolbar hidden={NONE_HIDDEN} onChange={nothing} onClose={nothing} />, "Customize Toolbar"],
    ["a window that can be moved", <MovedWindow />, "Moved"],
  ];

  it.each(takingTheKeyboard)("lets %s take the keyboard and close", (_, opened, name) => {
    answersWithAPromise(HTMLElement.prototype, "focus");

    const { unmount } = render(opened);

    expect(document.activeElement).toBe(screen.getByRole("dialog", { name }));
    expect(unmount).not.toThrow();
  });

  it("lets Settings' list of panes move the keyboard to each pane picked, and close", () => {
    answersWithAPromise(HTMLElement.prototype, "focus");
    const { unmount } = render(<PanesWithOnePicked />);
    expect(document.activeElement).toBe(screen.getByRole("tab", { name: FIRST_PANE }));

    expect(() => fireEvent.click(screen.getByRole("tab", { name: SECOND_PANE }))).not.toThrow();

    expect(document.activeElement).toBe(screen.getByRole("tab", { name: SECOND_PANE }));
    expect(unmount).not.toThrow();
  });

  it("lets an automation point's Set value box select what is typed there and close", () => {
    const selected = answersWithAPromise(HTMLInputElement.prototype, "select");

    const { unmount } = render(setPointValue);

    expect(selected.mock.contexts).toEqual([screen.getByRole("textbox", { name: "Value" })]);
    expect(unmount).not.toThrow();
  });
});

const pageSources = import.meta.glob<string>(["./**/*.{ts,tsx}", "!./**/*.test.{ts,tsx}", "!./testing/**", "!./node_modules/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});
const AN_EFFECT_WHOSE_BODY_IS_ONE_DOM_CALL = /\buse(?:Layout|Insertion)?Effect\(\s*\(\)\s*=>\s*(?:\w+\.current|document|window)\b/;

describe("what an effect hands React as its clean-up", () => {
  it("reads the page's own sources", () => {
    expect(Object.keys(pageSources)).toEqual(expect.arrayContaining(["./App.tsx", "./chat/BlendGrid.tsx"]));
  });

  it("is never what a call on a ref's element, the document or the window answers", () => {
    const handingBackADomAnswer = Object.entries(pageSources)
      .filter(([, source]) => AN_EFFECT_WHOSE_BODY_IS_ONE_DOM_CALL.test(source))
      .map(([path]) => path);

    expect(handingBackADomAnswer).toEqual([]);
  });
});
