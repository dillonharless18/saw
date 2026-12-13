import type { LevelView } from "./bridge";
import { METER_FLOOR_DBFS, meterReading } from "./meterReading";

interface LevelMeterProps {
  name: string;
  heard: LevelView | undefined;
}

export function LevelMeter({ name, heard }: LevelMeterProps) {
  const { dbfs, fill, clipped, words } = meterReading(heard);
  return (
    <div
      className={clipped ? "level-meter is-clipped" : "level-meter"}
      role="meter"
      aria-label={`${name}: level`}
      aria-valuemin={METER_FLOOR_DBFS}
      aria-valuemax={0}
      aria-valuenow={dbfs}
      aria-valuetext={words}
      title={`${name}’s level: ${words}`}
    >
      {fill > 0 && <div className="level-meter-fill" style={{ width: `${fill * 100}%` }} />}
    </div>
  );
}
