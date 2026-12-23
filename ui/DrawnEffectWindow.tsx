import type { EffectControl } from "./bridge";
import { controlReadout } from "./drawnEffects";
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
    <div className="drawn-window-knobs">
      {controls.map((control) => (
        <DrawnKnob key={control.id} title={title} control={control} sends={sends} />
      ))}
    </div>
  );
}

interface DrawnKnobProps {
  title: string;
  control: EffectControl;
  sends: DrawnEffectSends;
}

function DrawnKnob({ title, control, sends }: DrawnKnobProps) {
  const { rest } = control;
  const readout = controlReadout(control);
  const stepper = useKnobStepper({
    name: `${title}: ${control.name}`,
    min: control.least,
    max: control.most,
    rest,
    value: control.value,
    readout,
    title: (shown) => `${control.name}: ${shown}. Drag up or down, or Option-click to put it back to ${readout(rest)}.`,
    onChange: (value) => sends.onMove(control.id, value),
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
