import { useEffect, useId, useMemo, useReducer, useRef, useState, type KeyboardEvent } from "react";

import type { Bridge } from "../bridge";
import { messageOf } from "../errors";
import { useKeysBackToOpener } from "../givingKeysBack";
import type { ColourTheme } from "../themes/colourTheme";
import { colourThemeTitle, coloursNamed, isMadeNotSaved, SAWS_OWN_COLOURS, type GalleryColourTheme } from "../themes/gallery";
import { SIDES, type Side } from "../themes/tokens";
import { coloursShown, focusLeft, focusReached, NOTHING_TRIED_ON, pointerLeft, pointerReached, tileAfterKey, triedOn, turnedInWords } from "../themes/tryingOn";
import { alreadyWorkedOut, stillToWorkOut, workedOutOnce } from "../themes/workedOut";
import { isYours, startFrom, type ColourThemesChangeOf } from "../themes/yours";
import { useEveryColourTheme, useKeptColourTheme, type TryColoursOn } from "../useColourTheme";
import { useShownTheme } from "../useTheme";
import { ColourThemePicture, type PictureColours } from "./ColourThemePicture";
import { MakeYourOwn } from "./MakeYourOwn";
import { YourColourThemeActions } from "./YourColourThemeActions";

export type ColourGalleryBridge = Pick<Bridge, "colourTheme" | "setColourTheme" | "onColourTheme" | "yourColourThemes" | "keepYourColourThemes" | "onYourColourThemes" | "theme" | "onTheme">;

export const TILES_ACROSS = 6;

const thisSideFirst = (side: Side): Side[] => [side, ...SIDES.filter((each) => each !== side)];

function useGalleryWorkedOut(every: readonly GalleryColourTheme[], side: Side): void {
  const [, oneMoreWorkedOut] = useReducer((count: number) => count + 1, 0);
  const themes = useMemo(() => every.flatMap(({ theme }): ColourTheme[] => (theme === null ? [] : [theme])), [every]);
  useEffect(() => {
    const waiting = stillToWorkOut(themes, thisSideFirst(side));
    let timer: number | undefined;
    const workOutFrom = (at: number) => {
      if (at === waiting.length) return;
      timer = window.setTimeout(() => {
        workedOutOnce(waiting[at].theme, waiting[at].side);
        oneMoreWorkedOut();
        workOutFrom(at + 1);
      }, 0);
    };
    workOutFrom(0);
    return () => window.clearTimeout(timer);
  }, [themes, side]);
}

const pictureColours = ({ theme }: GalleryColourTheme, side: Side): PictureColours =>
  theme === null ? { of: "saws-own" } : { of: "a-colour-theme", tokens: alreadyWorkedOut(theme, side)?.tokens ?? null };

const turnedOf = (shown: GalleryColourTheme, side: Side): string | null =>
  shown.theme === null ? null : turnedInWords(isMadeNotSaved(shown) ? "this theme" : shown.name, side, alreadyWorkedOut(shown.theme, side)?.turned ?? []);

export function ColourGallery({ bridge, onTryOn }: { bridge: ColourGalleryBridge; onTryOn: TryColoursOn }) {
  const hintId = useId();
  const { colourTheme: keptName, failed: readFailed } = useKeptColourTheme(bridge);
  const { yours, every, failed: yoursFailed } = useEveryColourTheme(bridge);
  const { shown: side } = useShownTheme(bridge);
  const [trying, setTrying] = useState(NOTHING_TRIED_ON);
  const [failed, setFailed] = useState<string | null>(null);
  const [makingOne, setMaking] = useState(false);
  const making = useKeysBackToOpener(() => setMaking(false));
  const tiles = useRef<(HTMLButtonElement | null)[]>([]);
  useGalleryWorkedOut(every, side);

  const tried = triedOn(trying);
  useEffect(() => {
    if (!makingOne) onTryOn(tried === null ? null : coloursNamed(tried, every));
  }, [onTryOn, tried, every, makingOne]);
  useEffect(() => () => onTryOn(null), [onTryOn]);

  const kept = coloursNamed(keptName ?? SAWS_OWN_COLOURS.name, every);
  const shown = coloursNamed(coloursShown(kept.name, trying), every);
  const turned = turnedOf(shown, side);
  const reachedByTab = trying.focused ?? (isMadeNotSaved(kept) ? SAWS_OWN_COLOURS.name : kept.name);

  const changeYours = async (changeOf: ColourThemesChangeOf): Promise<boolean> => {
    try {
      const change = changeOf(await bridge.yourColourThemes());
      if (!change.ok) {
        setFailed(change.why);
        return false;
      }
      await bridge.keepYourColourThemes(change.kept);
      setFailed(null);
      return true;
    } catch (why) {
      setFailed(messageOf(why));
      return false;
    }
  };

  const startMaking = () => {
    setFailed(null);
    setTrying(NOTHING_TRIED_ON);
    setMaking(true);
  };

  const keep = (name: string) =>
    bridge.setColourTheme(name).then(
      () => setFailed(null),
      (why: unknown) => {
        setFailed(messageOf(why));
        setTrying((now) => focusLeft(now, name));
      },
    );

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const at = tiles.current.findIndex((tile) => tile === event.target);
    const next = at === -1 ? null : tileAfterKey(at, event.key, every.length, TILES_ACROSS);
    if (next === null) return;
    event.preventDefault();
    tiles.current[next]?.focus();
  };

  return (
    <>
      {keptName !== null && makingOne && <MakeYourOwn start={startFrom(kept)} side={side} yours={yours} onTryOn={onTryOn} onChange={changeYours} onClose={making.dismiss} />}
      {keptName !== null && !makingOne && (
        <fieldset className="settings-choice">
          <legend>Colours</legend>
          <p id={hintId} className="settings-hint">
            Point at a colour theme to try it on SAW; click it to keep it. It is kept for SAW as a whole.
          </p>
          <div role="listbox" aria-label="Colour themes" aria-describedby={hintId} className="colour-gallery" style={{ gridTemplateColumns: `repeat(${TILES_ACROSS}, minmax(0, 1fr))` }} onKeyDown={onKeyDown}>
            {every.map((each, place) => (
              <button
                key={each.name}
                ref={(tile) => {
                  tiles.current[place] = tile;
                }}
                type="button"
                role="option"
                aria-selected={each.name === kept.name}
                tabIndex={each.name === reachedByTab ? 0 : -1}
                className="colour-tile"
                onMouseEnter={() => setTrying((now) => pointerReached(now, each.name))}
                onMouseLeave={() => setTrying((now) => pointerLeft(now, each.name))}
                onFocus={() => setTrying((now) => focusReached(now, each.name))}
                onBlur={() => setTrying((now) => focusLeft(now, each.name))}
                onClick={(event) => {
                  event.currentTarget.focus();
                  setTrying((now) => focusReached(now, each.name));
                  void keep(each.name);
                }}
              >
                <ColourThemePicture colours={pictureColours(each, side)} />
                <span className="colour-tile-name">{each.name}</span>
              </button>
            ))}
          </div>
          <p role="status" className="settings-hint colour-theme-shown">
            <strong>{colourThemeTitle(shown)}.</strong> {shown.says}.{turned !== null && ` ${turned}`}
          </p>
          <div className="colour-theme-actions">
            <button ref={making.opener} type="button" onClick={startMaking}>
              Make your own…
            </button>
            {isYours(yours, kept.name) && <YourColourThemeActions name={kept.name} onChange={changeYours} />}
          </div>
        </fieldset>
      )}
      {readFailed !== null && <p role="alert">{readFailed}</p>}
      {yoursFailed !== null && <p role="alert">{yoursFailed}</p>}
      {failed !== null && <p role="alert">{failed}</p>}
    </>
  );
}
