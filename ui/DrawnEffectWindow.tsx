import { Fragment, useState } from "react";

import type { EffectControl } from "./bridge";
import { drawnRows, knobOf } from "./drawnEffects";
import { clickGivingKeysBack } from "./givingKeysBack";
import { KnobFace, useKnobStepper } from "./Knob";
import { useMovedWindow } from "./useMovedWindow";
import type { Place } from "./windowPlace";

export interface DrawnEffectSends {
  onMove(control: number, value: number): Promise<void>;
  onDragStart(): void;
  onDragEnd(): void;
}

export interface DrawnEffectWindowProps {
  title: string;
  controls: readonly EffectControl[];
  sends: DrawnEffectSends;
  onClose(): void;
}

const FIRST_PLACE: Place = { left: 160, top: 120 };

export function DrawnEffectWindow({ title, controls, sends, onClose }: DrawnEffectWindowProps) {
  const { place, own, startMoving } = useMovedWindow(FIRST_PLACE);
  return (
    <section
      ref={own}
      className="drawn-window"
      role="dialog"
      aria-modal="false"
      aria-label={title}
      tabIndex={-1}
      style={{ left: place.left, top: place.top }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        onClose();
      }}
    >
      <header className="drawn-window-bar" onMouseDown={startMoving}>
        <h2 className="drawn-window-title">{title}</h2>
        <button type="button" className="drawn-window-close" aria-label={`Close ${title}`} title="Close" onClick={clickGivingKeysBack(onClose)}>
          ×
        </button>
      </header>
      <DrawnControls title={title} controls={controls} sends={sends} />
    </section>
  );
}

interface DrawnControlsProps {
  title: string;
  controls: readonly EffectControl[];
  sends: DrawnEffectSends;
}

function DrawnControls({ title, controls, sends }: DrawnControlsProps) {
  return (
    <div className="drawn-window-body">
      {drawnRows(controls).map(({ row, switches, knobs }) => (
        <Fragment key={row}>
          {switches.map((control) => (
            <DrawnChoice key={control.id} title={title} control={control} sends={sends} />
          ))}
          {knobs.length > 0 && (
            <div className="drawn-window-knobs">
              {knobs.map((control) => (
                <DrawnKnob key={control.id} title={title} control={control} sends={sends} />
              ))}
            </div>
          )}
        </Fragment>
      ))}
    </div>
  );
}

interface DrawnControlProps {
  title: string;
  control: EffectControl;
  sends: DrawnEffectSends;
}

function DrawnChoice({ title, control, sends }: DrawnControlProps) {
  const [pending, setPending] = useState<number | null>(null);
  const chosen = pending ?? Math.round(control.value);
  const choose = (index: number) => {
    if (index === chosen) return;
    setPending(index);
    void sends.onMove(control.id, index).finally(() => setPending(null));
  };
  return (
    <div role="group" aria-label={`${title}: ${control.name}`} className="segmented drawn-choice">
      {control.valueNames.map((name, index) => (
        <button key={name} type="button" className="quiet toolbar-switch" aria-pressed={index === chosen} onClick={() => choose(index)}>
          {name}
        </button>
      ))}
    </div>
  );
}

function DrawnKnob({ title, control, sends }: DrawnControlProps) {
  const knob = knobOf(control);
  const stepper = useKnobStepper({
    name: `${title}: ${control.name}`,
    min: knob.min,
    max: knob.max,
    rest: knob.rest,
    value: knob.value,
    readout: knob.readout,
    title: (shown) => `${control.name}: ${shown}. Drag up or down, or Option-click to put it back to ${knob.readout(knob.rest)}.`,
    onChange: (step) => sends.onMove(control.id, knob.sent(step)),
    onDragStart: sends.onDragStart,
    onDragEnd: sends.onDragEnd,
  });
  return (
    <div className="drawn-knob">
      <KnobFace arc="fromStart" stepper={stepper} />
      <span className="drawn-knob-name" aria-hidden="true">
        {control.name}
      </span>
      <span className="drawn-knob-value" aria-hidden="true">
        {stepper.shownReadout}
      </span>
    </div>
  );
}
