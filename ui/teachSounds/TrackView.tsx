import { useId, useState, type CSSProperties } from "react";

import { dismissingOnClick, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { classNames } from "./classNames";
import { type Recording, type RecordingKey, recordingsOf, removeQuestion } from "./recordings";
import { padShown } from "./teaching";
import { colourShown, hitsShown, laneWidth, PIXELS_PER_SECOND, soundShownName } from "./teachingViews";
import { useRowsInView } from "./useRowsInView";
import { menuOpeners, type TeachingViewProps } from "./viewProps";

export const DRAG_MOVES_THE_WHOLE_SOUND = "Drag a hit to another drum to move its whole sound there, in every recording.";

type GridProps = Omit<TeachingViewProps, "onRemoveRecording"> & { recording: Recording | null };

function RecordingGrid({ taught, recording, picked, busy, drag, onPick, onPlayHit, onMenu }: GridProps) {
  const hits = recording?.hits ?? [];
  const width = laneWidth(recording?.length ?? 0);
  const rows = [...taught.pads].reverse();
  const scroller = useRowsInView<HTMLDivElement>(
    rows,
    hits.map((placed) => placed.sound.pad),
  );
  return (
    <div className="teach-view">
      <div ref={scroller} className="teach-track">
        <div className="teach-track-pads">
          {rows.map((pad) => (
            <button
              key={pad}
              type="button"
              className={classNames("teach-track-pad", picked === pad && "is-picked")}
              aria-pressed={picked === pad}
              disabled={busy}
              onClick={() => onPick(pad)}
            >
              {padShown(pad)}
            </button>
          ))}
        </div>
        <div className="teach-track-lane">
          <div className="teach-track-rows" style={{ width: `max(100%, ${width}px)` }}>
            {rows.map((pad) => (
              <div
                key={pad}
                role="group"
                aria-label={padShown(pad)}
                className={classNames("teach-track-row", drag.over === pad && "is-over", picked === pad && "is-picked")}
                {...drag.target(pad)}
              >
                {hits
                  .filter((placed) => placed.sound.pad === pad)
                  .map(({ sound, hit, seconds }) => (
                    <button
                      key={`${sound.id}-${hit}`}
                      type="button"
                      className={classNames("teach-note", drag.held?.id === sound.id && "is-held")}
                      style={{ left: seconds * PIXELS_PER_SECOND, "--sound": colourShown(sound.colour) } as CSSProperties}
                      aria-label={`${soundShownName(sound)}, hit ${hit + 1}`}
                      disabled={busy}
                      onPointerDown={drag.grab(sound)}
                      onClick={() => onPlayHit(sound.id, hit)}
                      {...menuOpeners(sound, hit, onMenu)}
                    />
                  ))}
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

function AskingToRemove({ question, onRemove, onKeepIt }: { question: string; onRemove(): void; onKeepIt: Dismiss }) {
  const asked = useId();
  return (
    <div className="teach-recording-asking" role="group" aria-label="Remove this recording?" aria-describedby={asked}>
      <span id={asked} className="teach-hint">
        {question}
      </span>
      <button type="button" onClick={onRemove}>
        Remove
      </button>
      <button type="button" autoFocus aria-describedby={asked} onClick={dismissingOnClick(onKeepIt)}>
        Keep it
      </button>
    </div>
  );
}

function RemoveRecording({ recording, props }: { recording: Recording; props: TeachingViewProps }) {
  const [asking, setAsking] = useState(false);
  const question = useKeysBackToOpener(() => setAsking(false));
  if (asking) {
    return (
      <AskingToRemove
        question={removeQuestion(props.taught.sounds, recording)}
        onRemove={() => {
          setAsking(false);
          props.onRemoveRecording(recording.key);
        }}
        onKeepIt={question.dismiss}
      />
    );
  }
  return (
    <button ref={question.opener} type="button" className="quiet teach-recording-remove" aria-label={`Remove ${recording.name}`} disabled={props.busy} onClick={() => setAsking(true)}>
      Remove…
    </button>
  );
}

function RecordingShown({ recording, props }: { recording: Recording; props: TeachingViewProps }) {
  return (
    <>
      <RecordingGrid {...props} recording={recording} />
      <p className="teach-hint">{DRAG_MOVES_THE_WHOLE_SOUND}</p>
    </>
  );
}

function Newest({ recording, props }: { recording: Recording; props: TeachingViewProps }) {
  const titleId = useId();
  const title = recording.key === null ? recording.name : "Newest recording";
  return (
    <section className="teach-recording" aria-labelledby={titleId}>
      <div className="teach-recording-head">
        <h4 id={titleId} className="teach-recording-title">
          {title}
          <span className="teach-recording-count">
            {recording.key === null ? "" : `${recording.name} · `}
            {hitsShown(recording.hits.length)}
          </span>
        </h4>
        <RemoveRecording recording={recording} props={props} />
      </div>
      <RecordingShown recording={recording} props={props} />
    </section>
  );
}

function Earlier({ recording, open, onToggle, props }: { recording: Recording; open: boolean; onToggle(): void; props: TeachingViewProps }) {
  const bodyId = useId();
  return (
    <li className="teach-recording">
      <button type="button" className="quiet teach-recording-fold" aria-expanded={open} aria-controls={bodyId} onClick={onToggle}>
        <span className="teach-recording-fold-mark" aria-hidden="true">
          {open ? "▾" : "▸"}
        </span>
        {recording.name}
        <span className="teach-recording-count">{hitsShown(recording.hits.length)}</span>
      </button>
      <div id={bodyId} hidden={!open}>
        {open && (
          <>
            <RemoveRecording recording={recording} props={props} />
            <RecordingShown recording={recording} props={props} />
          </>
        )}
      </div>
    </li>
  );
}

export function TrackView(props: TeachingViewProps) {
  const recordings = recordingsOf(props.taught.sounds);
  const [opened, setOpened] = useState<ReadonlySet<RecordingKey>>(new Set());
  const newest = recordings.at(-1);
  const earlier = recordings.slice(0, -1).reverse();
  const toggle = (key: RecordingKey) =>
    setOpened((was) => {
      const now = new Set(was);
      if (!now.delete(key)) now.add(key);
      return now;
    });
  if (newest === undefined) return <RecordingGrid {...props} recording={null} />;
  return (
    <div className="teach-recordings">
      <Newest key={String(newest.key)} recording={newest} props={props} />
      {earlier.length > 0 && (
        <section className="teach-earlier" aria-label={earlier.length === 1 ? "Earlier recording" : "Earlier recordings"}>
          <h4 className="teach-recording-title">{earlier.length === 1 ? "Earlier recording" : "Earlier recordings"}</h4>
          <ul className="teach-earlier-list">
            {earlier.map((recording) => (
              <Earlier key={String(recording.key)} recording={recording} open={opened.has(recording.key)} onToggle={() => toggle(recording.key)} props={props} />
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
