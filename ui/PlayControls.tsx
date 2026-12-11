import type { TransportView } from "./bridge";

const isCountingIn = ({ countInBeat }: TransportView) => countInBeat !== null;
export const aTakeIsUnderway = (transport: TransportView) => transport.recording || isCountingIn(transport);
const transportWords = (transport: TransportView) =>
  isCountingIn(transport) ? `Count-in ${transport.countInBeat}` : transport.recording ? "Recording" : transport.playing ? "Playing" : "Stopped";

const RECORD_TITLES = {
  countingIn: "Record what you play onto the track showing, after a bar's count-in when stopped (R)",
  atOnce: "Record what you play onto the track showing, at once (R)",
};

export function PlayControls({ transport, countIn, onToggle, onRecord }: { transport: TransportView; countIn: boolean; onToggle: () => void; onRecord: () => void }) {
  const underway = aTakeIsUnderway(transport);
  return (
    <>
      <button type="button" className="primary" onClick={onToggle}>
        {transport.playing || isCountingIn(transport) ? "Stop" : "Play"}
      </button>
      <button type="button" className="tool" title={countIn ? RECORD_TITLES.countingIn : RECORD_TITLES.atOnce} disabled={underway} onClick={onRecord}>
        Record
      </button>
      <p className={underway ? undefined : "muted"} style={{ margin: 0, color: underway ? "var(--recording)" : undefined }}>
        {transportWords(transport)}
      </p>
    </>
  );
}
