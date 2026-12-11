import type { PluginsView, TrackId, TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";
import { pluginIsMissing, pluginName } from "./soundMenu";

interface TrackPluginProps {
  track: TrackView;
  plugins: PluginsView;
  onOpenPlugin(trackId: TrackId): void;
}

export function TrackPlugin({ track, plugins, onOpenPlugin }: TrackPluginProps) {
  if (track.plugin === null) return null;
  return (
    <div className="track-plugin-row">
      {pluginIsMissing(track, plugins) ? <MissingPlugin track={track} /> : <OpenPlugin track={track} onOpenPlugin={onOpenPlugin} />}
    </div>
  );
}

function MissingPlugin({ track }: Pick<TrackPluginProps, "track">) {
  return (
    <span
      className="track-plugin-missing"
      role="status"
      aria-label={`${track.name}: plugin missing`}
      title={`The plugin ${track.name} plays through is not installed or could not load, so ${track.name} is silent. Its settings are kept and come back once it loads.`}
    >
      Plugin missing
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
  const name = pluginName(track, plugins);
  if (pluginIsMissing(track, plugins)) {
    return (
      <span
        className="track-plugin-missing track-plugin-name"
        role="status"
        aria-label={`${track.name}: plugin ${name} missing`}
        title={`The plugin ${track.name} plays through is not installed or could not load, so ${track.name} is silent. Its settings are kept and come back once it loads.`}
      >
        {`${name} (missing)`}
      </span>
    );
  }
  return (
    <button
      type="button"
      className="track-plugin track-plugin-name"
      aria-label={`${track.name}: open plugin ${name}`}
      title={`Open ${name}, the plugin ${track.name} plays through, in its own window. What you set there is saved with the project.`}
      onClick={clickGivingKeysBack(() => onOpenPlugin(track.id))}
    >
      {name}
    </button>
  );
}
