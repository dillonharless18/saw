import type { Dispatch, SetStateAction } from "react";

import { TOOLBAR_KEYS, withKey } from "../appKeys";
import { GRID_OPTIONS, notesSelectedWord, readoutText, selectionKey, sharedVelocity } from "../appView";
import { BarsField } from "../BarsField";
import { TimeSignaturePicker } from "../TimeSignaturePicker";
import type { Bridge, EditCommand, Hearing, KeyboardName, NoteRef, NoteView, PadView, ProjectView, ProposalView, RecordInput, ScaleInfo, Tick, TrackId, TransportView } from "../bridge";
import { KeyboardStatus } from "../KeyboardStatus";
import { KeyPicker } from "../KeyPicker";
import { KeySnapSwitch } from "../KeySnapSwitch";
import { MicReadout } from "../MicReadout";
import { aTakeIsUnderway, PlayControls } from "../PlayControls";
import { RecordInputSwitch } from "../RecordInputSwitch";
import { TempoField } from "../TempoField";
import type { TempoNudge } from "../tempoNudge";
import { ToolbarKey } from "../ToolbarKey";
import { ToolbarSwitch, type SwitchWords } from "../ToolbarSwitch";
import { ToolbarSlot, ToolbarZone } from "../ToolbarZone";
import type { MenuAt } from "../useKeptOnScreen";
import { VelocityField } from "../VelocityField";
import { selectedBars, WHY_IT_WORKS, type WhyBars } from "../model/whyItWorks/whyFacts";
import { countsIn, inputZoneHasControls, snapsAHumToTheKey, takesARecordInput } from "./recordInputs";
import { shows, zoneShown, type ToolbarHidden, type ToolbarItem } from "./toolbarItems";

function RecordInputControls({
  bridge,
  whole,
  shownTrack,
  onDrumTrack,
  onPickInput,
  onSetKeySnap,
  shown,
}: {
  bridge: Bridge;
  whole: ProjectView;
  shownTrack: TrackId | null;
  onDrumTrack: boolean;
  onPickInput: (input: RecordInput) => void;
  onSetKeySnap: (on: boolean) => void;
  shown: (item: ToolbarItem) => boolean;
}) {
  if (!takesARecordInput(whole, shownTrack)) return null;
  return (
    <>
      {shown("record_input") && <RecordInputSwitch bridge={bridge} input={whole.recordInput} onDrumTrack={onDrumTrack} onPick={onPickInput} />}
      {shown("key_snap") && snapsAHumToTheKey(whole, onDrumTrack) && <KeySnapSwitch on={whole.keySnap} hasKey={whole.key !== null} onSet={onSetKeySnap} />}
    </>
  );
}

const isTextEntry = (target: EventTarget) => target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;

const CYCLE_WORDS: SwitchWords = {
  label: "Cycle",
  whenOn: "Cycle on: play goes round the cycle's bars",
  whenOff: "Cycle off: play runs from the playhead to the end of the project",
  command: "toggleCycle",
};

const METRONOME_WORDS: SwitchWords = {
  label: "Metronome",
  whenOn: "Metronome on: it clicks while playing or recording",
  whenOff: "Metronome off: no click while playing or recording",
  command: "toggleMetronome",
};

const PENCIL_WORDS: SwitchWords = {
  label: "Pencil",
  whenOn: "Pencil: a click on empty grid draws a note, a drag draws a longer one",
  whenOff: "Pencil: a click on empty grid draws a note, a drag draws a longer one",
  command: "togglePencil",
};

const COUNT_IN_WORDS: SwitchWords = {
  label: "Count-in",
  whenOn: `Count-in on: ${TOOLBAR_KEYS.record} from stopped clicks one bar before recording`,
  whenOff: `Count-in off: ${TOOLBAR_KEYS.record} from stopped records at once`,
};

const SNAP_WORDS: SwitchWords = {
  label: "Snap",
  whenOn: "Snap on: each pass recorded lands its notes' starts on the Grid step",
  whenOff: "Snap off: a recording keeps its timing as played",
};

function SelectedCount({ count }: { count: number }) {
  if (count === 0) return null;
  return (
    <p className="muted" style={{ margin: 0 }}>
      {count} {notesSelectedWord(count)} selected
    </p>
  );
}

function SelectionReadout({ notes, meter, pads }: { notes: NoteView[]; meter: ProjectView; pads: PadView[] | null }) {
  if (notes.length === 0) return null;
  return (
    <p role="status" aria-label="Selected notes" className="readout">
      {readoutText(notes, meter, pads)}
    </p>
  );
}

function WhyItWorks({ notes, ticksPerBar, answering, onAsk }: { notes: readonly NoteView[]; ticksPerBar: number; answering: boolean; onAsk: (bars: WhyBars) => void }) {
  const bars = selectedBars(notes, ticksPerBar);
  if (!bars) return null;
  const title = answering ? "Claude is answering; ask when it has finished" : `Ask Claude what SAW finds in the selection's bars. Nothing changes`;
  return (
    <button type="button" className="tool" title={title} disabled={answering} onClick={() => onAsk(bars)}>
      {WHY_IT_WORKS}
    </button>
  );
}

function SelectionVelocity({
  notes,
  revision,
  onChange,
}: {
  notes: NoteView[];
  revision: number;
  onChange: (notes: NoteView[]) => void;
}) {
  if (notes.length === 0) return null;
  return (
    <VelocityField
      key={selectionKey(notes)}
      velocity={sharedVelocity(notes)}
      revision={revision}
      onChange={(velocity) => onChange(notes.map((note) => ({ ...note, velocity })))}
    />
  );
}

function HearingStatus({ hearing, playing }: { hearing: Hearing; playing: boolean }) {
  return (
    <p role="status" aria-label="Now hearing" className={`hearing is-${hearing}`}>
      {playing ? "Hearing" : "Stopped on"} the <strong>{hearing}</strong>
      <span className="muted"> · A switches{playing ? "" : ` · ${TOOLBAR_KEYS.togglePlayback} plays`}</span>
    </p>
  );
}

function GridPicker({ grid, onPick }: { grid: Tick; onPick: (ticks: Tick) => void }) {
  return (
    <label className="muted">
      Grid{" "}
      <select aria-label="Grid" value={grid} onChange={(e) => onPick(Number(e.target.value))}>
        {GRID_OPTIONS.map((o) => (
          <option key={o.ticks} value={o.ticks}>
            {o.label}
          </option>
        ))}
      </select>
    </label>
  );
}

function ProjectFields({
  project,
  scales,
  revision,
  onEdit,
  tempo,
  shown,
}: {
  project: ProjectView;
  scales: ScaleInfo[];
  revision: number;
  onEdit: (command: EditCommand) => void;
  tempo: TempoNudge;
  shown: (item: ToolbarItem) => boolean;
}) {
  return (
    <>
      {shown("key") && <KeyPicker projectKey={project.key} scales={scales} onChange={(key) => onEdit({ type: "setKey", key })} />}
      {shown("meter") && <TimeSignaturePicker timeSignature={project.timeSignature} onChange={(timeSignature) => onEdit({ type: "setTimeSignature", timeSignature })} />}
      {shown("bars") && <BarsField bars={project.lengthBars} revision={revision} onChange={(bars) => onEdit({ type: "setLength", bars })} />}
      {shown("tempo") && <TempoField bpm={project.tempoBpm} revision={revision} onChange={(bpm) => onEdit({ type: "setTempo", bpm })} nudge={tempo} />}
    </>
  );
}

export interface ToolbarActions {
  readonly toggle: () => void;
  readonly record: () => void;
  readonly toggleCycle: () => void;
  readonly toggleMetronome: () => void;
  readonly toggleCountIn: () => void;
  readonly pickRecordInput: (input: RecordInput) => void;
  readonly setKeySnap: (on: boolean) => void;
  readonly toggleRecordSnap: () => void;
  readonly togglePencil: () => void;
  readonly fit: () => void;
  readonly setGrid: (ticks: Tick) => void;
  readonly edit: (command: EditCommand) => void;
  readonly setVelocities: (notes: NoteView[]) => void;
  readonly setToolbarMenuAt: Dispatch<SetStateAction<MenuAt | null>>;
  readonly tempo: TempoNudge;
  readonly askWhy: (bars: WhyBars) => void;
  readonly claudeAnswering: boolean;
}

export interface AppToolbarProps {
  readonly bridge: Bridge;
  readonly whole: ProjectView | null;
  readonly project: ProjectView | null;
  readonly shownTrack: TrackId | null;
  readonly onDrumTrack: boolean;
  readonly transport: TransportView;
  readonly proposal: ProposalView | null;
  readonly toolbarHidden: ToolbarHidden;
  readonly pencil: boolean;
  readonly grid: Tick;
  readonly scales: ScaleInfo[];
  readonly coreAnswers: number;
  readonly selection: readonly NoteRef[];
  readonly selectedNotes: NoteView[];
  readonly chosenNotes: NoteView[];
  readonly pads: PadView[] | null;
  readonly keyboards: KeyboardName[] | null;
  readonly dialogIsUp: boolean;
  readonly actions: ToolbarActions;
}

export function AppToolbar({
  bridge,
  whole,
  project,
  shownTrack,
  onDrumTrack,
  transport,
  proposal,
  toolbarHidden,
  pencil,
  grid,
  scales,
  coreAnswers,
  selection,
  selectedNotes,
  chosenNotes,
  pads,
  keyboards,
  dialogIsUp,
  actions,
}: AppToolbarProps) {
  const { toggle, record, toggleCycle, toggleMetronome, toggleCountIn, pickRecordInput, setKeySnap, toggleRecordSnap, togglePencil, fit, setGrid, edit, setVelocities, setToolbarMenuAt } = actions;
  const { playing } = transport;
  const takeUnderway = aTakeIsUnderway(transport);
  const onToolbar = (item: ToolbarItem) => shows(toolbarHidden, item);
  return (
    <header
      className="toolbar"
      inert={dialogIsUp}
      onContextMenu={(event) => {
        if (!whole || isTextEntry(event.target)) return;
        event.preventDefault();
        setToolbarMenuAt({ x: event.clientX, y: event.clientY });
      }}
    >
      <div className="toolbar-row">
        <ToolbarZone name="Transport">
          <PlayControls transport={transport} countIn={countsIn(whole)} onToggle={toggle} onRecord={record} />
        </ToolbarZone>
        {whole && (
          <>
            {zoneShown(toolbarHidden, "Recording") && (
              <ToolbarZone name="Recording">
                {onToolbar("cycle") && <ToolbarSwitch words={CYCLE_WORDS} on={whole.cycleOn} onToggle={toggleCycle} />}
                {onToolbar("metronome") && <ToolbarSwitch words={METRONOME_WORDS} on={whole.metronomeOn} onToggle={toggleMetronome} />}
                {onToolbar("count_in") && <ToolbarSwitch words={COUNT_IN_WORDS} on={whole.countInOn} onToggle={toggleCountIn} />}
              </ToolbarZone>
            )}
            {inputZoneHasControls(whole, shownTrack, onDrumTrack, onToolbar) && (
              <ToolbarZone name="Input">
                <RecordInputControls
                  bridge={bridge}
                  whole={whole}
                  shownTrack={shownTrack}
                  onDrumTrack={onDrumTrack}
                  onPickInput={pickRecordInput}
                  onSetKeySnap={setKeySnap}
                  shown={onToolbar}
                />
                {onToolbar("record_snap") && <ToolbarSwitch words={SNAP_WORDS} on={whole.recordSnap} onToggle={toggleRecordSnap} />}
              </ToolbarZone>
            )}
          </>
        )}
        <ToolbarSlot name="Status">
          {proposal && <HearingStatus hearing={proposal.hearing} playing={playing} />}
          <MicReadout bridge={bridge} takeUnderway={takeUnderway} />
        </ToolbarSlot>
      </div>
      <div className="toolbar-row">
        {zoneShown(toolbarHidden, "Editing") && (
          <ToolbarZone name="Editing">
            {onToolbar("pencil") && <ToolbarSwitch words={PENCIL_WORDS} on={pencil} onToggle={togglePencil} />}
            {onToolbar("fit") && (
              <button type="button" className="tool" title={withKey("Show the whole project", "fit")} aria-keyshortcuts={TOOLBAR_KEYS.fit} onClick={fit}>
                Fit
                <ToolbarKey command="fit" />
              </button>
            )}
            {onToolbar("grid") && <GridPicker grid={grid} onPick={setGrid} />}
          </ToolbarZone>
        )}
        {project && zoneShown(toolbarHidden, "Project") && (
          <ToolbarZone name="Project">
            <ProjectFields project={project} scales={scales} revision={coreAnswers} onEdit={edit} tempo={actions.tempo} shown={onToolbar} />
          </ToolbarZone>
        )}
        {onToolbar("selection") && (
          <ToolbarSlot name="Selection">
            <SelectedCount count={selection.length} />
            {project && <SelectionReadout notes={selectedNotes} meter={project} pads={pads} />}
            <SelectionVelocity notes={chosenNotes} revision={coreAnswers} onChange={setVelocities} />
            {project && <WhyItWorks notes={chosenNotes} ticksPerBar={project.ticksPerBar} answering={actions.claudeAnswering} onAsk={actions.askWhy} />}
          </ToolbarSlot>
        )}
        {keyboards && onToolbar("midi_keyboard") && (
          <ToolbarZone name="MIDI keyboard">
            <KeyboardStatus opened={keyboards} />
          </ToolbarZone>
        )}
      </div>
    </header>
  );
}
