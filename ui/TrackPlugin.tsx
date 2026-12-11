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
      {pluginIsMissing(track, plugins) ? (
        <MissingPlugin track={track} label={`${track.name}: plugin missing`}>
          Plugin missing
        </MissingPlugin>
      ) : (
        <OpenPlugin track={track} onOpenPlugin={onOpenPlugin} />
      )}
    </div>
  );
}

interface MissingPluginProps extends Pick<TrackPluginProps, "track"> {
  label: string;
  className?: string;
  children: React.ReactNode;
}

function MissingPlugin({ track, label, className = "track-plugin-missing", children }: MissingPluginProps) {
  return (
    <span
      className={className}
      role="status"
      aria-label={label}
      title={`The plugin ${track.name} plays through is not installed or could not load, so ${track.name} is silent. Its settings are kept and come back once it loads.`}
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
  const name = pluginName(track, plugins);
  if (pluginIsMissing(track, plugins)) {
    return (
      <MissingPlugin track={track} label={`${track.name}: plugin ${name} missing`} className="track-plugin-missing track-plugin-name is-missing">
        <span className="track-plugin-name-text">{name}</span> (missing)
      </MissingPlugin>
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
