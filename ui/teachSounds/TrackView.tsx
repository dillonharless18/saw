import { useId, useState } from "react";

import { dismissingOnClick, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { classNames } from "./classNames";
import { DrumLanes, DrumNote } from "./DrumLanes";
import { earlierTitle, newestTitle, type Recording, type RecordingKey, recordingsOf, removeQuestion } from "./recordings";
import { padShown } from "./teaching";
import { colourShown, hitsShown, soundShownName } from "./teachingViews";
import { menuOpeners, type TeachingViewProps } from "./viewProps";

export const DRAG_MOVES_THE_WHOLE_SOUND = "Drag a hit to another drum to move its whole sound there, in every recording.";

type GridProps = Omit<TeachingViewProps, "onRemoveRecording"> & { recording: Recording | null };

function RecordingGrid({ taught, recording, picked, busy, drag, onPick, onPlayHit, onMenu }: GridProps) {
  return (
    <DrumLanes
      pads={taught.pads}
      hits={recording?.hits ?? []}
      padOf={(placed) => placed.sound.pad}
      length={recording?.length ?? 0}
      drag={drag}
      picked={picked}
      padHead={(pad) => (
        <button type="button" className={classNames("teach-track-pad", picked === pad && "is-picked")} aria-pressed={picked === pad} disabled={busy} onClick={() => onPick(pad)}>
          {padShown(pad)}
        </button>
      )}
      note={({ sound, hit, seconds }) => (
        <DrumNote
          key={`${sound.id}-${hit}`}
          seconds={seconds}
          colour={colourShown(sound.colour)}
          label={`${soundShownName(sound)}, hit ${hit + 1}`}
          held={drag.held?.id === sound.id}
          busy={busy}
          onGrab={drag.grab(sound)}
          onPlay={() => onPlayHit(sound.id, hit)}
          openers={menuOpeners(sound, hit, onMenu)}
        />
      )}
    />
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
  const { title, shown } = newestTitle(recording);
  return (
    <section className="teach-recording" aria-labelledby={titleId}>
      <div className="teach-recording-head">
        <h4 id={titleId} className="teach-recording-title">
          {title}
          <span className="teach-recording-count">
            {shown === null ? "" : `${shown} · `}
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
        <section className="teach-earlier" aria-label={earlierTitle(earlier.length)}>
          <h4 className="teach-recording-title">{earlierTitle(earlier.length)}</h4>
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
