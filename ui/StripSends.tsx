import type { BusId, BusView, EffectStrip, SendView, Tick } from "./bridge";
import { choiceGivingKeysBack, clickGivingKeysBack } from "./givingKeysBack";
import { MOST_SENT, NOTHING_SENT } from "./sendAmount";
import { Slider } from "./Slider";
import { busesToAdd, sendNamed, sendsShown, type SendActions, type SendShown } from "./sendActions";

export interface StripSendsProps {
  name: string;
  of: EffectStrip;
  sends: readonly SendView[];
  mayAddTo: readonly BusId[];
  buses: readonly BusView[];
  playheadTick: Tick;
  actions: SendActions;
}

const NO_BUS_PICKED = "";

const sendTitle = (name: string, bus: string) => (readout: string) =>
  `${sendNamed(name, bus)}: ${readout}, taken after its fader. Drag left or right, or Option-click to send nothing.`;

function addTitle(name: string, offered: number, buses: number) {
  if (buses === 0) return `There is no bus yet to send ${name} to.`;
  if (offered === 0) return `${name} already sends to every bus it may. A bus never sends back to one that feeds it.`;
  return `Send ${name} to a bus as well, after its fader. The send starts at nothing: turn it up to hear it there.`;
}

interface SendLineProps extends Pick<StripSendsProps, "name" | "of" | "actions"> {
  send: SendShown;
}

function SendLine({ name, of, actions, send }: SendLineProps) {
  return (
    <div className="mix-send">
      <Slider
        name={`${name}: send to ${send.bus}`}
        label={send.bus}
        min={NOTHING_SENT}
        max={MOST_SENT}
        rest={NOTHING_SENT}
        value={send.amount}
        setBy={send.setBy}
        readout={String}
        title={sendTitle(name, send.bus)}
        onChange={(amount) => actions.onAmount(of, send.busId, amount)}
        onDragStart={actions.onDragStart}
        onDragEnd={actions.onDragEnd}
      />
      <button
        type="button"
        className="quiet mix-send-remove"
        aria-label={`${name}: take off the send to ${send.bus}`}
        title={`Take off ${sendNamed(name, send.bus)}.`}
        onClick={clickGivingKeysBack(() => void actions.onRemove(of, send.busId))}
      >
        ×
      </button>
    </div>
  );
}

export function StripSends({ name, of, sends, mayAddTo, buses, playheadTick, actions }: StripSendsProps) {
  const offered = busesToAdd(mayAddTo, buses);
  return (
    <>
      {sendsShown(name, sends, buses, playheadTick).map((send) => (
        <SendLine key={send.busId} name={name} of={of} actions={actions} send={send} />
      ))}
      <select
        className="mix-send-menu"
        aria-label={`${name}: add a send`}
        title={addTitle(name, offered.length, buses.length)}
        value={NO_BUS_PICKED}
        disabled={offered.length === 0}
        onChange={choiceGivingKeysBack((busId) => void actions.onAdd(of, Number(busId), sends.length))}
      >
        <option value={NO_BUS_PICKED} disabled>
          + Send
        </option>
        {offered.map((bus) => (
          <option key={bus.id} value={bus.id}>
            {bus.name}
          </option>
        ))}
      </select>
    </>
  );
}
