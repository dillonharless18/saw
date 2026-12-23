import type { LaneSetting, LaneToAdd } from "../automationLane";

export interface LaneSwitch {
  type: "switch";
  setting: LaneSetting;
  name: string;
  inWords: string;
  on: boolean;
  hasCurve: boolean;
}

export interface MoreLanes {
  type: "more";
  slot: number;
  effect: string;
  lanes: readonly LaneToAdd[];
}

interface LaneSwitchesProps {
  row: readonly (LaneSwitch | MoreLanes)[];
  onToggle(setting: LaneSetting): void;
}

const switchTitle = ({ on, inWords, hasCurve }: LaneSwitch) => `${on ? "Hide" : "Show"} the ${inWords} lane${hasCurve ? " (it has a curve)" : ""}`;

const NO_LANE_PICKED = "";

function AddALane({ more, onToggle }: { more: MoreLanes; onToggle(setting: LaneSetting): void }) {
  const picked = (value: string) => more.lanes.find((lane) => lane.setting === value);
  return (
    <select
      className="lane-more"
      aria-label={`${more.effect}: add a lane`}
      title={`Show a lane for another of ${more.effect}'s knobs. A knob with a curve, or with its lane showing, has its own switch here.`}
      value={NO_LANE_PICKED}
      onChange={(event) => {
        const lane = picked(event.target.value);
        if (lane) onToggle(lane.setting);
      }}
    >
      <option value={NO_LANE_PICKED} disabled>
        {`${more.effect} \u203a add a lane\u2026`}
      </option>
      {more.lanes.map((lane) => (
        <option key={lane.setting} value={lane.setting}>
          {lane.name}
        </option>
      ))}
    </select>
  );
}

export function LaneSwitches({ row, onToggle }: LaneSwitchesProps) {
  return (
    <>
      {row.map((each) =>
        each.type === "more" ? (
          <AddALane key={`more:${each.slot}`} more={each} onToggle={onToggle} />
        ) : (
          <button
            key={each.setting}
            type="button"
            aria-pressed={each.on}
            className="track-switch lane-switch"
            data-has-curve={each.hasCurve}
            title={switchTitle(each)}
            onClick={() => onToggle(each.setting)}
          >
            {each.name}
          </button>
        ),
      )}
    </>
  );
}
