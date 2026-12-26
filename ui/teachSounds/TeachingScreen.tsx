import { useCallback, useId, useRef, useState, type ComponentType, type KeyboardEvent } from "react";

import { HitMenu, type HitMenuAt } from "./HitMenu";
import { KitView } from "./KitView";
import { SoundStrip } from "./SoundStrip";
import { StacksView } from "./StacksView";
import { NOTHING_TAUGHT, padTitled } from "./teaching";
import { TEACHING_VIEW_KEPT, TEACHING_VIEWS, teachingViewKept, type TeachingView } from "./teachingViews";
import { TakeTrackView } from "./TakeTrackView";
import { TrackView } from "./TrackView";
import { type TakeToFixBridge, useTakeToFix } from "./useTakeToFix";
import { useSoundDrag } from "./useSoundDrag";
import { type Listening, type TaughtSoundsBridge, useTaughtSounds } from "./useTaughtSounds";
import type { TeachingViewProps } from "./viewProps";

export const TEACHES_NO_NOTES = "Teaches SAW your sounds. Adds no notes to your song.";
export const WHAT_YOU_TAUGHT = "What you taught SAW";

export type TeachingBridge = TaughtSoundsBridge & TakeToFixBridge;

const VIEWS: Record<TeachingView, ComponentType<TeachingViewProps>> = { Track: TrackView, Kit: KitView, Stacks: StacksView };

function keptView(): TeachingView {
  return teachingViewKept(localStorage.getItem(TEACHING_VIEW_KEPT));
}

function useTeachingView() {
  const [view, setView] = useState<TeachingView>(keptView);
  return [
    view,
    (next: TeachingView) => {
      localStorage.setItem(TEACHING_VIEW_KEPT, next);
      setView(next);
    },
  ] as const;
}

function recordWords(listening: Listening, picked: string | null): string {
  if (listening !== null) return "Stop";
  return picked === null ? "Record a Phrase" : `Record ${padTitled(picked)} Only`;
}

function listeningWords(listening: NonNullable<Listening>): string {
  return listening.onPad === null
    ? "Listening… beatbox a short phrase, then Stop"
    : `Listening… beatbox only your ${listening.onPad}, then Stop`;
}

function ViewTabs({ view, onView, panelId }: { view: TeachingView; onView(view: TeachingView): void; panelId: string }) {
  const tabs = useRef(new Map<TeachingView, HTMLButtonElement>());
  const onKey = (event: KeyboardEvent) => {
    const at = TEACHING_VIEWS.indexOf(view);
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    event.stopPropagation();
    const next = TEACHING_VIEWS[(at + step + TEACHING_VIEWS.length) % TEACHING_VIEWS.length];
    onView(next);
    tabs.current.get(next)?.focus();
  };
  return (
    <div role="tablist" aria-label="Views" className="segmented teach-views" onKeyDown={onKey}>
      {TEACHING_VIEWS.map((each) => (
        <button
          key={each}
          ref={(tab) => {
            if (tab) tabs.current.set(each, tab);
          }}
          type="button"
          role="tab"
          aria-selected={each === view}
          aria-controls={panelId}
          tabIndex={each === view ? 0 : -1}
          onClick={() => onView(each)}
        >
          {each}
        </button>
      ))}
    </div>
  );
}

export interface TeachingScreenProps {
  bridge: TeachingBridge;
  take: number | null;
  onTaught(aTakeShows: boolean): void;
  onNoTake(): void;
}

export function TeachingScreen({ bridge, take, onTaught, onNoTake }: TeachingScreenProps) {
  const hintId = useId();
  const panelId = useId();
  const aTakeShows = useRef(false);
  const taughtNow = useCallback(() => onTaught(aTakeShows.current), [onTaught]);
  const sounds = useTaughtSounds(bridge, taughtNow);
  const { taught, told, added, listening, start, stop } = sounds;
  const fixing = useTakeToFix({ bridge, takeAsked: take, showTaught: sounds.showTaught, tell: sounds.tell, onTaught: taughtNow, onNoTake });
  aTakeShows.current = fixing.take !== null;
  const [view, setView] = useTeachingView();
  const [picked, setPicked] = useState<string | null>(null);
  const [menu, setMenu] = useState<HitMenuAt | null>(null);
  const busy = listening !== null;
  const drag = useSoundDrag(sounds.move, busy);
  const unreadable = Boolean(taught?.refused);
  const View = VIEWS[view];
  const viewProps: TeachingViewProps | null =
    taught === null
      ? null
      : {
          taught,
          picked,
          busy,
          drag,
          onPick: (pad) => setPicked((was) => (was === pad ? null : pad)),
          onPlaySound: sounds.playSound,
          onPlayHit: sounds.playHit,
          onPlayPad: sounds.playPad,
          onMenu: (at) => {
            if (!busy) setMenu(at);
          },
          onRemoveRecording: sounds.removeRecording,
        };

  return (
    <div className="teach">
      {fixing.take !== null && !unreadable && <TakeTrackView take={fixing.take} busy={busy} onTeach={fixing.teach} onPlay={fixing.play} />}
      {fixing.take !== null && !unreadable && <h3 className="teach-take-title">{WHAT_YOU_TAUGHT}</h3>}
      <div className="teach-bar">
        <button
          type="button"
          className="teach-record"
          aria-describedby={hintId}
          disabled={unreadable && !busy}
          onClick={() => (busy ? stop() : start(picked))}
        >
          {recordWords(listening, picked)}
        </button>
        {busy && <span role="status">{listeningWords(listening)}</span>}
        {!busy && picked !== null && (
          <span className="teach-picked">
            Every hit you record is taught as your {picked}.{" "}
            <button type="button" className="teach-unpick" onClick={() => setPicked(null)}>
              Record Any Drum
            </button>
          </span>
        )}
        <span className="teach-bar-end">
          <ViewTabs view={view} onView={setView} panelId={panelId} />
        </span>
      </div>
      <p id={hintId} className="teach-hint">
        <strong className="teach-hint-lead">{TEACHES_NO_NOTES}</strong> Beatbox a short phrase and SAW finds the sounds in it, each in its own colour; each new recording only adds
        to what you taught. To teach one drum, pick it first. R with Voice on a drum track then uses these in every project; drums already recorded don't change.
      </p>
      {taught?.refused && <p role="alert">{taught.refused}</p>}
      {told !== null && <p role="alert">{told}</p>}
      {added !== null && (
        <p role="status" className="teach-added">
          {added}
        </p>
      )}
      {viewProps !== null && !unreadable && (
        <div id={panelId} role="tabpanel" aria-label={view} className={view === "Track" ? "teach-panel" : "teach-view"}>
          <View {...viewProps} />
        </div>
      )}
      {taught !== null && taught.sounds.length === 0 && !unreadable && <p className="teach-hint">{NOTHING_TAUGHT}</p>}
      {taught !== null && taught.sounds.length > 0 && <SoundStrip sounds={taught.sounds} busy={busy} onRename={sounds.rename} onDelete={sounds.remove} />}
      {menu !== null && taught !== null && (
        <HitMenu at={menu} pads={taught.pads} onSplit={sounds.split} onMove={sounds.move} onClose={() => setMenu(null)} />
      )}
    </div>
  );
}
