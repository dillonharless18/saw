import { Fragment, useState } from "react";

import type { EffectControl, KnobView, Tick } from "./bridge";
import { curveDriven, drawnRows, followsItsCurve, followsItsCurveHere, knobOf } from "./drawnEffects";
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
  knobs: readonly KnobView[];
  playheadTick: Tick;
  sends: DrawnEffectSends;
  onClose(): void;
}

const FIRST_PLACE: Place = { left: 160, top: 120 };

export function DrawnEffectWindow({ title, controls, knobs, playheadTick, sends, onClose }: DrawnEffectWindowProps) {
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
      <DrawnControls title={title} controls={followed(controls, knobs, playheadTick)} sends={sends} />
    </section>
  );
}

interface FollowedControl extends EffectControl {
  byCurve: boolean;
}

const followed = (controls: readonly EffectControl[], knobs: readonly KnobView[], playheadTick: Tick): FollowedControl[] =>
  controls.map((control) => {
    const driven = curveDriven(knobs, control.id, playheadTick);
    return driven === null ? { ...control, byCurve: false } : { ...control, value: driven, byCurve: true };
  });

interface DrawnControlsProps {
  title: string;
  controls: readonly FollowedControl[];
  sends: DrawnEffectSends;
}

function DrawnControls({ title, controls, sends }: DrawnControlsProps) {
  const byCurve = controls.filter((control) => control.byCurve);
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
      {byCurve.length > 0 && (
        <div className="drawn-window-notes small">
          {byCurve.map((control) => (
            <p key={control.id}>{followsItsCurve(control.name)}</p>
          ))}
        </div>
      )}
    </div>
  );
}

interface DrawnControlProps {
  title: string;
  control: FollowedControl;
  sends: DrawnEffectSends;
}

function DrawnChoice({ title, control, sends }: DrawnControlProps) {
  const [pending, setPending] = useState<number | null>(null);
  const chosen = control.byCurve ? Math.round(control.value) : (pending ?? Math.round(control.value));
  const choose = (index: number) => {
    if (index === chosen || control.byCurve) return;
    setPending(index);
    void sends.onMove(control.id, index).finally(() => setPending(null));
  };
  return (
    <div
      role="group"
      aria-label={`${title}: ${control.name}`}
      className={control.byCurve ? "segmented drawn-choice slider-set-elsewhere" : "segmented drawn-choice"}
      title={control.byCurve ? followsItsCurve(control.name) : undefined}
    >
      {control.valueNames.map((name, index) => (
        <button key={name} type="button" className="quiet toolbar-switch" aria-pressed={index === chosen} disabled={control.byCurve} onClick={() => choose(index)}>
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
    setBy: control.byCurve ? followsItsCurveHere(control.name) : undefined,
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
