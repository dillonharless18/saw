import type { SoundView, TrackId, TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";
import { soundNameOf } from "./soundMenu";

interface SoundButtonProps {
  track: TrackView;
  sounds: readonly SoundView[];
  onOpenSound(trackId: TrackId): void;
}

const opensSettingsOf = (track: TrackView, name: string) =>
  `Open the settings of ${name}, the sound ${track.name} plays with. What you set there is kept with this track and saved with the project.`;

export function SoundByName({ track, sounds, onOpenSound }: SoundButtonProps) {
  const name = soundNameOf(track, sounds);
  return (
    <button
      type="button"
      className="track-plugin track-plugin-name"
      aria-label={`${track.name}: edit sound ${name}`}
      title={opensSettingsOf(track, name)}
      onClick={clickGivingKeysBack(() => onOpenSound(track.id))}
    >
      {name}
    </button>
  );
}

export function EditSound({ track, sounds, onOpenSound }: SoundButtonProps) {
  return (
    <div className="track-plugin-row">
      <button
        type="button"
        className="track-plugin"
        aria-label={`${track.name}: edit sound`}
        title={opensSettingsOf(track, soundNameOf(track, sounds))}
        onClick={clickGivingKeysBack(() => onOpenSound(track.id))}
      >
        Edit sound
      </button>
    </div>
  );
}
