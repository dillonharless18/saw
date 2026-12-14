import type { PluginsView, TrackId, TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";
import { pluginAndSound, pluginAndSoundSpoken, pluginIsMissing, pluginName } from "./soundMenu";

interface TrackPluginProps {
  track: TrackView;
  plugins: PluginsView;
  onOpenPlugin(trackId: TrackId): void;
}

export function TrackPlugin({ track, plugins, onOpenPlugin }: TrackPluginProps) {
  if (track.plugin === null) return null;
  return (
    <div className="track-plugin-row">
      {pluginIsMissing(track, plugins) ? (
        <MissingPlugin track={track} label={`${track.name}: plugin missing`}>
          Plugin missing
        </MissingPlugin>
      ) : (
        <OpenPlugin track={track} onOpenPlugin={onOpenPlugin} />
      )}
      {track.pluginSound !== null && <PluginSound track={track} sound={track.pluginSound} />}
    </div>
  );
}

function PluginSound({ track, sound }: { track: TrackView; sound: string }) {
  return (
    <span className="track-plugin-sound" title={`${track.name}'s plugin is on the sound ${sound}`}>
      {sound}
    </span>
  );
}

interface MissingPluginProps extends Pick<TrackPluginProps, "track"> {
  label: string;
  shownInFull?: string;
  className?: string;
  children: React.ReactNode;
}

function MissingPlugin({ track, label, shownInFull, className = "track-plugin-missing", children }: MissingPluginProps) {
  const whatHappened = `The plugin ${track.name} plays through is not installed or could not load, so ${track.name} is silent. Its settings are kept and come back once it loads.`;
  return (
    <span
      className={className}
      role="status"
      aria-label={label}
      title={shownInFull === undefined ? whatHappened : `${shownInFull} (missing). ${whatHappened}`}
    >
      {children}
    </span>
  );
}

function OpenPlugin({ track, onOpenPlugin }: Pick<TrackPluginProps, "track" | "onOpenPlugin">) {
  return (
    <button
      type="button"
      className="track-plugin"
      aria-label={`${track.name}: open plugin`}
      title={`Open the plugin ${track.name} plays through, in its own window. What you set there is saved with the project.`}
      onClick={clickGivingKeysBack(() => onOpenPlugin(track.id))}
    >
      Open plugin
    </button>
  );
}

export function PluginByName({ track, plugins, onOpenPlugin }: TrackPluginProps) {
  const name = pluginAndSound(track, plugins);
  const spoken = pluginAndSoundSpoken(track, plugins);
  if (pluginIsMissing(track, plugins)) {
    return (
      <MissingPlugin track={track} label={`${track.name}: plugin ${spoken} missing`} shownInFull={name} className="track-plugin-missing track-plugin-name is-missing">
        <PluginAndSoundText track={track} plugins={plugins} /> (missing)
      </MissingPlugin>
    );
  }
  return (
    <button
      type="button"
      className="track-plugin track-plugin-name"
      aria-label={`${track.name}: open plugin ${spoken}`}
      title={`${name}. Open the plugin ${track.name} plays through, in its own window. What you set there is saved with the project.`}
      onClick={clickGivingKeysBack(() => onOpenPlugin(track.id))}
    >
      <PluginAndSoundText track={track} plugins={plugins} />
    </button>
  );
}

function PluginAndSoundText({ track, plugins }: Pick<TrackPluginProps, "track" | "plugins">) {
  return (
    <>
      <span className="track-plugin-name-text">{pluginName(track, plugins)}</span>
      {track.pluginSound !== null && (
        <>
          <span className="track-plugin-between"> · </span>
          <span className="track-plugin-sound-text">{track.pluginSound}</span>
        </>
      )}
    </>
  );
}
