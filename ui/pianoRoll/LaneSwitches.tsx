import type { LaneSetting } from "../automationLane";

export interface LaneSwitch {
  setting: LaneSetting;
  name: string;
  inWords: string;
  on: boolean;
  hasCurve: boolean;
}

interface LaneSwitchesProps {
  switches: readonly LaneSwitch[];
  onToggle(setting: LaneSetting): void;
}

const switchTitle = ({ on, inWords, hasCurve }: LaneSwitch) => `${on ? "Hide" : "Show"} the ${inWords} lane${hasCurve ? " (it has a curve)" : ""}`;

export function LaneSwitches({ switches, onToggle }: LaneSwitchesProps) {
  return (
    <>
      {switches.map((each) => (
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
      ))}
    </>
  );
}
