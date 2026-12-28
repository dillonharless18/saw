import type { ReactNode } from "react";

import type { LaneSetting, MoreLanes } from "../automationLane";
import { LANE_TOOLS, SHAPES, SHAPE_WORDS, TOOL_WORDS, type ChoiceWords, type LaneTool, type ShapeKind } from "../laneDrawing";
import { LaneSwitches, type LaneSwitch } from "./LaneSwitches";

export interface NoteLane {
  switch: ReactNode;
  lane: ReactNode;
}

interface LaneToolbarProps {
  gutter: number;
  noteLaneSwitch: ReactNode;
  switches: readonly (LaneSwitch | MoreLanes)[];
  onToggle(setting: LaneSetting): void;
  anyLaneShown: boolean;
  tool: LaneTool;
  onTool(tool: LaneTool): void;
  shape: ShapeKind;
  onShape(shape: ShapeKind): void;
}

export function LaneToolbar({ gutter, noteLaneSwitch, switches, onToggle, anyLaneShown, tool, onTool, shape, onShape }: LaneToolbarProps) {
  return (
    <div role="toolbar" aria-label="Show lanes" className="automation-lane-switches" style={{ paddingLeft: gutter }}>
      {noteLaneSwitch}
      <LaneSwitches row={switches} onToggle={onToggle} />
      {anyLaneShown && <PressedChoice label="Automation tool" options={LANE_TOOLS} words={TOOL_WORDS} picked={tool} onPick={onTool} />}
      {anyLaneShown && tool === "shape" && <PressedChoice label="Shape" options={SHAPES} words={SHAPE_WORDS} picked={shape} onPick={onShape} />}
    </div>
  );
}

interface PressedChoiceProps<T extends string> {
  label: string;
  options: readonly T[];
  words: Readonly<Record<T, ChoiceWords>>;
  picked: T;
  onPick(picked: T): void;
}

function PressedChoice<T extends string>({ label, options, words, picked, onPick }: PressedChoiceProps<T>) {
  return (
    <div role="group" aria-label={label} className="automation-lane-tools">
      {options.map((each) => (
        <button key={each} type="button" aria-pressed={each === picked} className="track-switch lane-switch" title={words[each].title} onClick={() => onPick(each)}>
          {words[each].name}
        </button>
      ))}
    </div>
  );
}
