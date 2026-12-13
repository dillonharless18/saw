import type { SoundView, TrackId, TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";

interface SoundButtonProps {
  track: TrackView;
  sounds: readonly SoundView[];
  onOpenSound(trackId: TrackId): void;
}

const soundNameOf = (track: TrackView, sounds: readonly SoundView[]) => sounds.find((sound) => sound.id === track.sound)?.name ?? track.sound;

export function SoundByName({ track, sounds, onOpenSound }: SoundButtonProps) {
  const name = soundNameOf(track, sounds);
  return (
    <button
      type="button"
      className="track-plugin track-plugin-name"
      aria-label={`${track.name}: edit sound ${name}`}
      title={`Open the settings of ${name}, the sound ${track.name} plays with. What you set there is kept with this track and saved with the project.`}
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
        title={`Open the settings of ${soundNameOf(track, sounds)}, the sound ${track.name} plays with. What you set there is kept with this track and saved with the project.`}
        onClick={clickGivingKeysBack(() => onOpenSound(track.id))}
      >
        Edit sound
      </button>
    </div>
  );
}
