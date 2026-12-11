import { TOOLBAR_KEYS, withKey } from "./appKeys";
import type { TransportView } from "./bridge";
import { ToolbarKey } from "./ToolbarKey";

const isCountingIn = ({ countInBeat }: TransportView) => countInBeat !== null;
export const aTakeIsUnderway = (transport: TransportView) => transport.recording || isCountingIn(transport);
const transportWords = (transport: TransportView) =>
  isCountingIn(transport) ? `Count-in ${transport.countInBeat}` : transport.recording ? "Recording" : transport.playing ? "Playing" : "Stopped";

const RECORD_TITLES = {
  countingIn: withKey("Record what you play onto the track showing, after a bar's count-in when stopped", "record"),
  atOnce: withKey("Record what you play onto the track showing, at once", "record"),
};

const playOrStop = (transport: TransportView) => (transport.playing || isCountingIn(transport) ? "Stop" : "Play");

export function PlayControls({ transport, countIn, onToggle, onRecord }: { transport: TransportView; countIn: boolean; onToggle: () => void; onRecord: () => void }) {
  const underway = aTakeIsUnderway(transport);
  const word = playOrStop(transport);
  return (
    <>
      <button type="button" className="primary" title={withKey(word, "togglePlayback")} aria-keyshortcuts={TOOLBAR_KEYS.togglePlayback} onClick={onToggle}>
        {word}
        <ToolbarKey command="togglePlayback" />
      </button>
      <button
        type="button"
        className="tool"
        title={countIn ? RECORD_TITLES.countingIn : RECORD_TITLES.atOnce}
        aria-keyshortcuts={TOOLBAR_KEYS.record}
        disabled={underway}
        onClick={onRecord}
      >
        Record
        <ToolbarKey command="record" />
      </button>
      <p className={underway ? undefined : "muted"} style={{ margin: 0, color: underway ? "var(--recording)" : undefined }}>
        {transportWords(transport)}
      </p>
    </>
  );
}
