import { useState } from "react";

import type { BusView, MeterHeard, PluginsView, Tick, TrackView } from "./bridge";
import { busStrip, keptHeardWords, namesInWords, tracksFeeding, type BusActions } from "./busActions";
import { EffectSlots } from "./EffectSlots";
import { busChainOf } from "./effectsMenu";
import { Knob } from "./Knob";
import { LevelMeter } from "./LevelMeter";
import { useDropTarget, type Carrying, type MixStrip } from "./mixCarrying";
import { NameBox, renamedUnlessKept } from "./NameBox";
import { HARD_SIDE, PAN_CENTRE, panInWords } from "./pan";
import { MOST_SENT, NOTHING_SENT } from "./reverbSend";
import type { SendActions } from "./sendActions";
import { Slider } from "./Slider";
import { StripLayout } from "./StripLayout";
import { StripSends } from "./StripSends";
import { chainActionsOf, ontoAnotherBusTitle, type EffectActions } from "./TrackEffects";
import { MENU_KEYS, MenuPanel, useMenuOpener } from "./TrackMenu";
import { Switch } from "./trackMixControls";
import { UprightFader } from "./UprightFader";
import type { MenuAt } from "./useKeptOnScreen";

export interface BusStripProps {
  bus: BusView;
  tracks: readonly TrackView[];
  buses: readonly BusView[];
  heard: MeterHeard | undefined;
  restVolume: number;
  playheadTick: Tick;
  plugins: PluginsView;
  effectActions: EffectActions;
  sendActions: SendActions;
  actions: BusActions;
  carrying: Carrying;
}

type BusControlProps = Pick<BusStripProps, "bus" | "actions">;

function BusReverbSend({ bus, actions }: BusControlProps) {
  return (
    <Slider
      name={`${bus.name}: reverb send`}
      label="Reverb"
      min={NOTHING_SENT}
      max={MOST_SENT}
      rest={NOTHING_SENT}
      value={bus.reverbSend}
      readout={String}
      title={(readout) => `${bus.name}’s reverb send: ${readout}, taken after its fader. Drag left or right, or Option-click to send nothing.`}
      onChange={(send) => actions.onReverbSend(bus.id, send)}
      onDragStart={actions.onDragStart}
      onDragEnd={actions.onDragEnd}
    />
  );
}

function BusPan({ bus, actions }: BusControlProps) {
  return (
    <div className="track-pan">
      <Knob
        name={`${bus.name}: pan`}
        label="Pan"
        arc="fromCentre"
        min={-HARD_SIDE}
        max={HARD_SIDE}
        rest={PAN_CENTRE}
        value={bus.pan}
        readout={panInWords}
        title={(readout) => `${bus.name}’s pan: ${readout}. Drag up or down, or Option-click to centre it.`}
        onChange={(pan) => actions.onPan(bus.id, pan)}
        onDragStart={actions.onDragStart}
        onDragEnd={actions.onDragEnd}
      />
    </div>
  );
}

const muteTitle = ({ name, muted }: BusView) => (muted ? `${name} is muted, and so are the tracks going to it. Click to hear it again.` : `Mute ${name} and the tracks going to it.`);

const soloTitle = ({ name, soloed }: BusView) =>
  soloed ? `${name} is soloed: you hear it and the tracks going to it. Click to end it.` : `Solo ${name}: hear it and the tracks going to it, without the rest.`;

function BusSwitches({ bus, actions }: BusControlProps) {
  return (
    <>
      <Switch label="M" fullName={`${bus.name}: mute`} on={bus.muted} title={muteTitle(bus)} onFlip={() => actions.onSetting(bus.id, { type: "muted", on: !bus.muted })} />
      <Switch
        label="S"
        fullName={`${bus.name}: solo`}
        on={bus.soloed}
        impliedBy={bus.keptHeardBy.length > 0 ? keptHeardWords(bus.keptHeardBy) : undefined}
        title={soloTitle(bus)}
        onFlip={() => actions.onSetting(bus.id, { type: "soloed", on: !bus.soloed })}
      />
    </>
  );
}

interface BusMenuProps {
  bus: BusView;
  at: MenuAt;
  onRename(): void;
  onDelete(): void;
  onClose(): void;
}

function BusMenu({ bus, at, onRename, onDelete, onClose }: BusMenuProps) {
  const chosen = (action: () => void) => () => {
    onClose();
    action();
  };
  return (
    <MenuPanel label={bus.name} at={at} className="clip-menu track-menu" onClose={onClose}>
      <button type="button" role="menuitem" title={`Give ${bus.name} another name. ⌘Z takes it back.`} onClick={chosen(onRename)}>
        Rename
      </button>
      <button type="button" role="menuitem" title={`Delete ${bus.name}. The tracks going to it go to Master. ⌘Z brings it back.`} onClick={chosen(onDelete)}>
        Delete
      </button>
    </MenuPanel>
  );
}

interface BusNameProps {
  bus: BusView;
  renaming: boolean;
  onStartRename(): void;
  onRenamed(): void;
  onRename: BusActions["onRename"];
  onMenu(event: React.MouseEvent<HTMLElement>): void;
}

function BusName({ bus, renaming, onStartRename, onRenamed, onRename, onMenu }: BusNameProps) {
  if (renaming) return <NameBox name={bus.name} label="Bus name" className="mix-strip-name-box" onDone={renamedUnlessKept(bus.name, (name) => onRename(bus.id, name), onRenamed)} />;
  return (
    <button
      type="button"
      className="quiet mix-strip-name"
      title={`Double-click to rename ${bus.name}. Right-click to rename or delete it.`}
      aria-keyshortcuts={MENU_KEYS}
      onDoubleClick={onStartRename}
      onContextMenu={onMenu}
    >
      {bus.name}
    </button>
  );
}

function FedBy({ bus, tracks }: Pick<BusStripProps, "bus" | "tracks">) {
  const feeding = tracksFeeding(bus, tracks);
  return <span className="mix-bus-from">{feeding.length === 0 ? "No track goes here" : `from ${namesInWords(feeding)}`}</span>;
}

export function BusStrip({ bus, tracks, buses, heard, restVolume, playheadTick, plugins, effectActions, sendActions, actions, carrying }: BusStripProps) {
  const [renaming, setRenaming] = useState(false);
  const here: MixStrip = { strip: "bus", bus };
  const { over, ...dropTarget } = useDropTarget(carrying, here);
  const menu = useMenuOpener(renaming, ".mix-strip-name");
  return (
    <div
      className={over ? "mix-strip is-user-bus is-drop-target" : "mix-strip is-user-bus"}
      role="group"
      aria-label={`${bus.name} strip`}
      onKeyDown={menu.openFromKeys}
      {...dropTarget}
    >
      <StripLayout
        heading="Effects"
        effects={
          <EffectSlots
            chain={busChainOf(bus, plugins)}
            plugins={plugins}
            actions={chainActionsOf(busStrip(bus), effectActions)}
            dragTitle={ontoAnotherBusTitle}
            onCarry={(place) => carrying.onCarry({ from: here, place })}
          />
        }
        sends={
          <>
            <BusReverbSend bus={bus} actions={actions} />
            <StripSends name={bus.name} of={busStrip(bus)} sends={bus.sends} mayAddTo={bus.busesItMaySendTo} buses={buses} playheadTick={playheadTick} actions={sendActions} />
          </>
        }
        out={
          <span className="mix-out is-fixed" title={`${bus.name} goes to Master. A bus never goes into another bus.`}>
            Master
          </span>
        }
        pan={<BusPan bus={bus} actions={actions} />}
        fader={
          <UprightFader
            name={`${bus.name}: volume`}
            title={(readout) => `${bus.name}’s volume: ${readout}. All the way up is as its tracks come in. Option-click to put it back there.`}
            volume={bus.volume}
            restVolume={restVolume}
            meter={<LevelMeter name={bus.name} heard={heard} upright />}
            onVolume={(volume) => actions.onSetting(bus.id, { type: "volume", volume })}
          />
        }
        switches={<BusSwitches bus={bus} actions={actions} />}
        note={<FedBy bus={bus} tracks={tracks} />}
        name={
          <BusName bus={bus} renaming={renaming} onStartRename={() => setRenaming(true)} onRenamed={() => setRenaming(false)} onRename={actions.onRename} onMenu={menu.openAtPointer} />
        }
      />
      {menu.at && <BusMenu bus={bus} at={menu.at} onRename={() => setRenaming(true)} onDelete={() => void actions.onDelete(bus.id)} onClose={menu.close} />}
    </div>
  );
}
