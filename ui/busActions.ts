import type { BusId, BusSetting, BusView, EffectStrip, HandStep, TrackId, TrackView } from "./bridge";
import { commandStep } from "./handStep";
import type { LiveSlider } from "./useLiveSlider";

export const BUS_NOT_MADE = "Could not make the bus";
export const BUS_NOT_CHANGED = "Could not change the bus";
export const BUS_NOT_RENAMED = "Could not rename the bus";
export const BUS_NOT_DELETED = "Could not delete the bus";
export const TRACK_NOT_ROUTED = "Could not change where the track goes";
export const BUS_PAN_NOT_CHANGED = "Could not pan the bus";
export const BUS_SEND_NOT_CHANGED = "Could not change the bus’s reverb send";

export interface BusActions {
  onNew(trackIds: TrackId[]): Promise<boolean>;
  onRename(busId: BusId, name: string): Promise<boolean>;
  onDelete(busId: BusId): Promise<boolean>;
  onRoute(trackId: TrackId, busId: BusId | null): Promise<boolean>;
  onPan(busId: BusId, pan: number): Promise<void>;
  onReverbSend(busId: BusId, send: number): Promise<void>;
  onSetting(busId: BusId, setting: BusSetting): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

export type StepOrSay = (step: HandStep, refused: string) => Promise<boolean>;

export function busActions(slider: LiveSlider, stepOrSay: StepOrSay, onSetting: BusActions["onSetting"]): BusActions {
  return {
    onNew: (trackIds) => stepOrSay({ type: "newBus", trackIds }, BUS_NOT_MADE),
    onRename: (busId, name) => stepOrSay(commandStep({ type: "renameBus", busId, name }), BUS_NOT_RENAMED),
    onDelete: (busId) => stepOrSay(commandStep({ type: "removeBus", busId }), BUS_NOT_DELETED),
    onRoute: (trackId, busId) => stepOrSay(commandStep({ type: "routeTrack", trackId, busId }), TRACK_NOT_ROUTED),
    onPan: (busId, pan) =>
      slider.move({
        live: { type: "busPan", busId, pan },
        step: { type: "setBusPan", busId, pan },
        refused: BUS_PAN_NOT_CHANGED,
      }),
    onReverbSend: (busId, send) =>
      slider.move({
        live: { type: "busSend", busId, send },
        step: { type: "setBusSend", busId, send },
        refused: BUS_SEND_NOT_CHANGED,
      }),
    onSetting,
    onDragStart: slider.onDragStart,
    onDragEnd: slider.onDragEnd,
  };
}

export const busStrip = (bus: Pick<BusView, "id">): EffectStrip => ({ strip: "bus", bus: bus.id });

export const MASTER_OUT = "master";
export const NEW_BUS_OUT = "new";

export type OutChoice = { to: "master" } | { to: "bus"; busId: BusId } | { to: "newBus" };

export function outChoiceOf(value: string): OutChoice {
  if (value === MASTER_OUT) return { to: "master" };
  if (value === NEW_BUS_OUT) return { to: "newBus" };
  return { to: "bus", busId: Number(value) };
}

export const outValueOf = (track: Pick<TrackView, "outputBus">): string => (track.outputBus === null ? MASTER_OUT : String(track.outputBus));

export const busGoneTo = (track: Pick<TrackView, "outputBus">, buses: readonly BusView[]): BusView | undefined =>
  buses.find((bus) => bus.id === track.outputBus);

export const tracksFeeding = (bus: Pick<BusView, "id">, tracks: readonly TrackView[]): string[] =>
  tracks.filter((track) => track.outputBus === bus.id).map((track) => track.name);

export function namesInWords(names: readonly string[]): string {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;
}

export const keptHeardWords = (keptHeardBy: readonly string[]): string =>
  `On because ${namesInWords(keptHeardBy)} ${keptHeardBy.length === 1 ? "is" : "are"} soloed.`;
