import { useEffect, useId, useRef, useState } from "react";

import { AskingFirst } from "../AskingFirst";
import { dismissingOnClick, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import type { Contrast, ColourTheme } from "../themes/colourTheme";
import type { GalleryColourTheme } from "../themes/gallery";
import { stripColours, stripGradient, STRIPS, withStripAt, type Strip } from "../themes/strips";
import type { Side } from "../themes/tokens";
import { turnedInWords } from "../themes/tryingOn";
import { alreadyWorkedOut, workedOutOnce } from "../themes/workedOut";
import { changedFrom, freeName, keptUnderAFreeName, savedAs, surprise, type ColourThemesChangeOf, type YourColourTheme } from "../themes/yours";
import type { TryColoursOn } from "../useColourTheme";
import { ColourThemeNameForm } from "./ColourThemeNameForm";

export const TRIED_ON_AT_MOST_EVERY_MS = 120;
export const BEING_MADE = "This theme";
const NOTHING_TURNED = "SAW turned nothing: every colour that carries a meaning can be seen and told apart.";

const beingMade = (theme: ColourTheme): GalleryColourTheme => ({ name: BEING_MADE, says: "Being made", theme });

function useTriedOnWhileMaking(theme: ColourTheme, side: Side, onTryOn: TryColoursOn): ColourTheme {
  const [onPage, setOnPage] = useState(theme);
  const latest = useRef(theme);
  const timer = useRef<number | null>(null);
  latest.current = theme;
  useEffect(() => {
    if (timer.current !== null || latest.current === onPage) return;
    timer.current = window.setTimeout(() => {
      timer.current = null;
      setOnPage(latest.current);
    }, TRIED_ON_AT_MOST_EVERY_MS);
  }, [theme, onPage]);
  useEffect(
    () => () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
    },
    [],
  );
  useEffect(() => {
    workedOutOnce(onPage, side);
    onTryOn(beingMade(onPage));
  }, [onPage, side, onTryOn]);
  return onPage;
}

export const keepTheseColoursQuestion = (name: string) => `Keep these colours? Keep saves them as “${name}”, which you can rename later.`;

function useKeptOnLeaving(start: ColourTheme, theme: ColourTheme, onChange: (change: ColourThemesChangeOf) => Promise<boolean>) {
  const leaving = useRef({ start, theme, onChange, settled: false });
  useEffect(() => {
    leaving.current = { ...leaving.current, theme, onChange };
  });
  useEffect(
    () => () => {
      const { start: from, theme: left, onChange: change, settled } = leaving.current;
      if (!settled && changedFrom(from, left)) void change(keptUnderAFreeName(left));
    },
    [],
  );
  return (settled: boolean) => {
    leaving.current.settled = settled;
  };
}

function StripInput({ strip, theme, drawnFor, side, onMove }: { strip: Strip; theme: ColourTheme; drawnFor: ColourTheme; side: Side; onMove(theme: ColourTheme): void }) {
  return (
    <label className="theme-strip">
      <span>{strip.label}</span>
      <input
        type="range"
        min={strip.from}
        max={strip.to}
        step={1}
        value={theme[strip.number]}
        style={{ background: stripGradient(stripColours(drawnFor, strip, side)) }}
        onChange={(event) => onMove(withStripAt(theme, strip, Number(event.target.value)))}
      />
    </label>
  );
}

export interface MakeYourOwnProps {
  start: ColourTheme;
  side: Side;
  yours: readonly YourColourTheme[];
  onTryOn: TryColoursOn;
  onChange(change: ColourThemesChangeOf): Promise<boolean>;
  onClose: Dismiss;
  random?: () => number;
}

export function MakeYourOwn({ start, side, yours, onTryOn, onChange, onClose, random = Math.random }: MakeYourOwnProps) {
  const moreId = useId();
  const [theme, setTheme] = useState(start);
  const [showingMore, setShowingMore] = useState(false);
  const [naming, setNaming] = useState(false);
  const [askingToKeep, setAskingToKeep] = useState(false);
  const keepQuestion = useKeysBackToOpener(() => setAskingToKeep(false));
  const settled = useKeptOnLeaving(start, theme, onChange);
  const onPage = useTriedOnWhileMaking(theme, side, onTryOn);
  const closedSettled = (from: Parameters<Dismiss>[0]) => {
    settled(true);
    onClose(from);
  };
  const keeping = (change: ColourThemesChangeOf, close: () => void) => {
    settled(true);
    void onChange(change).then((kept) => (kept ? close() : settled(false)));
  };
  const turned = turnedInWords(BEING_MADE.toLowerCase(), side, alreadyWorkedOut(onPage, side)?.turned ?? []);
  const setContrast = (contrast: Contrast) => setTheme((now) => ({ ...now, contrast }));
  const stripsShown = (more: boolean) =>
    STRIPS.filter((strip) => strip.more === more).map((strip) => <StripInput key={strip.number} strip={strip} theme={theme} drawnFor={onPage} side={side} onMove={setTheme} />);

  return (
    <fieldset className="settings-choice make-your-own">
      <legend>Make your own</legend>
      <p className="settings-hint">Drag the strips; SAW works out every other colour, and the whole window follows.</p>
      {stripsShown(false)}
      <button type="button" className="quiet make-your-own-more" aria-expanded={showingMore} aria-controls={moreId} onClick={() => setShowingMore((now) => !now)}>
        {showingMore ? "Fewer" : "More…"}
      </button>
      <div id={moreId} className="make-your-own-strips" hidden={!showingMore}>
        {stripsShown(true)}
      </div>
      <div className="make-your-own-row">
        <button type="button" onClick={() => setTheme(surprise(random, theme.contrast))}>
          Surprise me
        </button>
        <label className="dialog-check">
          <input type="checkbox" checked={theme.contrast === "bolder"} onChange={(event) => setContrast(event.target.checked ? "bolder" : "normal")} />
          Bolder contrast
        </label>
      </div>
      <p role="status" className="settings-hint">
        {turned ?? NOTHING_TURNED}
      </p>
      <div className="make-your-own-row">
        {naming && (
          <ColourThemeNameForm
            label="Name for this colour theme"
            start={freeName(yours)}
            submit="Save"
            onName={(name) => keeping((now) => savedAs(now, name, theme), () => onClose("keyboard"))}
            onCancel={() => setNaming(false)}
          />
        )}
        {askingToKeep && (
          <AskingFirst
            label="Keep these colours?"
            question={keepTheseColoursQuestion(freeName(yours))}
            shape={{ above: true }}
            className="settings-asking"
            act="Don't Keep"
            onAct={dismissingOnClick(closedSettled)}
            keep="Keep"
            onKeep={(from) => keeping(keptUnderAFreeName(theme), () => onClose(from))}
            onEscape={keepQuestion.dismiss}
          />
        )}
        {!naming && !askingToKeep && (
          <>
            <button type="button" onClick={() => setNaming(true)}>
              Save as…
            </button>
            <button
              ref={keepQuestion.opener}
              type="button"
              className="quiet"
              onClick={changedFrom(start, theme) ? () => setAskingToKeep(true) : dismissingOnClick(closedSettled)}
            >
              Close
            </button>
          </>
        )}
      </div>
    </fieldset>
  );
}
