import type { LevelView } from "./bridge";
import { meterFillOnTheFaderScale } from "./faderDecibels";
import { METER_FLOOR_DBFS, meterReading } from "./meterReading";

interface LevelMeterProps {
  name: string;
  heard: LevelView | undefined;
  upright?: boolean;
}

const meterClass = (clipped: boolean, upright: boolean) => ["level-meter", clipped && "is-clipped", upright && "is-upright"].filter(Boolean).join(" ");

export function LevelMeter({ name, heard, upright = false }: LevelMeterProps) {
  const reading = meterReading(heard);
  const { dbfs, clipped, words } = reading;
  const fill = upright ? meterFillOnTheFaderScale(reading) : reading.fill;
  return (
    <div
      className={meterClass(clipped, upright)}
      role="meter"
      aria-label={`${name}: level`}
      aria-valuemin={METER_FLOOR_DBFS}
      aria-valuemax={0}
      aria-valuenow={dbfs}
      aria-valuetext={words}
      title={`${name}’s level: ${words}`}
    >
      {fill > 0 && <div className="level-meter-fill" style={upright ? { height: `${fill * 100}%` } : { width: `${fill * 100}%` }} />}
    </div>
  );
}
