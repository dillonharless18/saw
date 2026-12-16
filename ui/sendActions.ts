import type { BusId, BusView, EditCommand, EffectStrip, SendView, Tick } from "./bridge";
import { curveSetsIt, followed } from "./automation";
import type { LiveSlider } from "./useLiveSlider";

export const SEND_NOT_CHANGED = "Could not change the send";
export const SEND_NOT_ADDED = "Could not add the send";
export const SEND_NOT_REMOVED = "Could not take the send off";

export interface SendActions {
  onAmount(of: EffectStrip, busId: BusId, amount: number): Promise<void>;
  onAdd(of: EffectStrip, busId: BusId, place: number): Promise<boolean>;
  onRemove(of: EffectStrip, busId: BusId): Promise<boolean>;
  onDragStart(): void;
  onDragEnd(): void;
}

export type EditOrSay = (command: EditCommand, refused: string) => Promise<boolean>;

export function sendActions(slider: LiveSlider, editOrSay: EditOrSay): SendActions {
  return {
    onAmount: (of, busId, amount) =>
      slider.move({
        live: { type: "send", of, busId, amount },
        step: { type: "setSend", of, busId, amount },
        refused: SEND_NOT_CHANGED,
      }),
    onAdd: (of, busId, place) => editOrSay({ type: "addSend", of, place, busId }, SEND_NOT_ADDED),
    onRemove: (of, busId) => editOrSay({ type: "removeSend", of, busId }, SEND_NOT_REMOVED),
    onDragStart: slider.onDragStart,
    onDragEnd: slider.onDragEnd,
  };
}

export interface SendShown {
  busId: BusId;
  bus: string;
  amount: number;
  setBy: ((readout: string) => string) | undefined;
}

export const busName = (buses: readonly BusView[], busId: BusId) => buses.find((bus) => bus.id === busId)?.name ?? `Bus ${busId}`;

export function sendsShown(strip: string, sends: readonly SendView[], buses: readonly BusView[], tick: Tick): SendShown[] {
  return sends.map(({ busId, amount, curve }) => {
    const bus = busName(buses, busId);
    const now = followed(amount, curve, tick);
    return { busId, bus, amount: now.value, setBy: now.byCurve ? curveSetsIt(`${strip}’s send to ${bus}`) : undefined };
  });
}

export const busesToAdd = (mayAddTo: readonly BusId[], buses: readonly BusView[]): BusView[] => buses.filter((bus) => mayAddTo.includes(bus.id));
