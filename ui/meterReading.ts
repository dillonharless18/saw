import type { MeterHeard } from "./bridge";

export const METER_FLOOR_DBFS = -60;
const FULL_SCALE_DBFS = 0;

export interface MeterReading {
  dbfs: number;
  fill: number;
  clipped: boolean;
  words: string;
}

const SILENT: MeterReading = { dbfs: METER_FLOOR_DBFS, fill: 0, clipped: false, words: "silent" };

const withoutNegativeZero = (value: number) => value + 0;

const onTheScale = (dbfs: number) => Math.min(FULL_SCALE_DBFS, Math.max(METER_FLOOR_DBFS, dbfs));

export function meterReading(heard: MeterHeard | undefined): MeterReading {
  if (heard === undefined) return SILENT;
  const dbfs = onTheScale(20 * Math.log10(heard.level));
  const rounded = withoutNegativeZero(Math.round(dbfs));
  return {
    dbfs: rounded,
    fill: (dbfs - METER_FLOOR_DBFS) / (FULL_SCALE_DBFS - METER_FLOOR_DBFS),
    clipped: heard.clipped,
    words: heard.clipped ? "clipping" : `${rounded} dB`,
  };
}
