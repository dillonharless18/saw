import { Slider } from "./Slider";

export const MASTER_AT_REST = 100;

export interface MasterRowProps {
  volume: number;
  onVolume(percent: number): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

export function MasterRow({ volume, onVolume, onDragStart, onDragEnd }: MasterRowProps) {
  return (
    <div className="master-row" role="group" aria-label="Master">
      <span className="master-name">Master</span>
      <Slider
        name="Master: volume"
        min={0}
        max={MASTER_AT_REST}
        rest={MASTER_AT_REST}
        value={volume}
        readout={(percent) => `${percent}%`}
        title={() => "The master volume turns everything you hear down: all the way up is as written. Option-click to put it back there."}
        onChange={onVolume}
        onDragStart={onDragStart}
        onDragEnd={onDragEnd}
      />
    </div>
  );
}
