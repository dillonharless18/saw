import type { PluginsView, TrackId, TrackView } from "./bridge";
import { clickGivingKeysBack } from "./givingKeysBack";
import { NOT_RUNNING_WORD, pluginAndSound, pluginAndSoundSpoken, pluginName, pluginStateOf, type PluginState } from "./soundMenu";

interface TrackPluginProps {
  track: TrackView;
  plugins: PluginsView;
  onOpenPlugin(trackId: TrackId): void;
  onRestartPlugin(trackId: TrackId): void;
}

type NotRunning = Exclude<PluginState, "running">;

interface Shown {
  onItsOwn: string;
  byName: string;
  spoken: string;
  restarts: boolean;
  whatHappened(name: string): string;
}

const ANSWER_ITS_WINDOW =
  "A plugin that shows a window of its own while it loads, such as an update prompt, waits for your answer there. Restart it, then answer that window.";

const SHOWN: Record<NotRunning, Shown> = {
  starting: {
    onItsOwn: "Starting…",
    byName: NOT_RUNNING_WORD.starting,
    spoken: "starting",
    restarts: false,
    whatHappened: (name) =>
      `SAW is waiting for the plugin ${name} plays through to start. If the plugin opened a window of its own, such as an update prompt, it may be waiting for your answer there.`,
  },
  late: {
    onItsOwn: "Didn't start",
    byName: NOT_RUNNING_WORD.late,
    spoken: "did not start",
    restarts: true,
    whatHappened: (name) => `The plugin ${name} plays through took too long to start, so ${name} is silent. ${ANSWER_ITS_WINDOW} Its settings are kept.`,
  },
  missing: {
    onItsOwn: "Plugin missing",
    byName: NOT_RUNNING_WORD.missing,
    spoken: "missing",
    restarts: true,
    whatHappened: (name) => `The plugin ${name} plays through is not installed or could not load, so ${name} is silent. Its settings are kept and come back once it loads.`,
  },
};

export function TrackPlugin({ track, plugins, onOpenPlugin, onRestartPlugin }: TrackPluginProps) {
  if (track.plugin === null) return null;
  const state = pluginStateOf(track, plugins);
  return (
    <div className="track-plugin-row">
      {state === "running" ? (
        <OpenPlugin track={track} onOpenPlugin={onOpenPlugin} />
      ) : (
        <NotRunningPlugin track={track} shown={SHOWN[state]} label={`${track.name}: plugin ${SHOWN[state].spoken}`} onRestartPlugin={onRestartPlugin}>
          {SHOWN[state].onItsOwn}
        </NotRunningPlugin>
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

interface NotRunningPluginProps extends Pick<TrackPluginProps, "track" | "onRestartPlugin"> {
  shown: Shown;
  label: string;
  shownInFull?: string;
  className?: string;
  children: React.ReactNode;
}

function NotRunningPlugin({ track, shown, label, shownInFull, className = "track-plugin-missing", onRestartPlugin, children }: NotRunningPluginProps) {
  const whatHappened = shown.whatHappened(track.name);
  return (
    <>
      <span className={className} role="status" aria-label={label} title={shownInFull === undefined ? whatHappened : `${shownInFull} (${shown.byName}). ${whatHappened}`}>
        {children}
      </span>
      {shown.restarts && <RestartPlugin track={track} onRestartPlugin={onRestartPlugin} />}
    </>
  );
}

function RestartPlugin({ track, onRestartPlugin }: Pick<TrackPluginProps, "track" | "onRestartPlugin">) {
  return (
    <button
      type="button"
      className="quiet track-plugin"
      aria-label={`${track.name}: restart plugin`}
      title={`Start the plugin ${track.name} plays through again, with its settings. The project is not changed.`}
      onClick={clickGivingKeysBack(() => onRestartPlugin(track.id))}
    >
      Restart
    </button>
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

export function PluginByName({ track, plugins, onOpenPlugin, onRestartPlugin }: TrackPluginProps) {
  const name = pluginAndSound(track, plugins);
  const spoken = pluginAndSoundSpoken(track, plugins);
  const state = pluginStateOf(track, plugins);
  if (state !== "running") {
    const shown = SHOWN[state];
    return (
      <NotRunningPlugin
        track={track}
        shown={shown}
        label={`${track.name}: plugin ${spoken} ${shown.spoken}`}
        shownInFull={name}
        className="track-plugin-missing track-plugin-name is-missing"
        onRestartPlugin={onRestartPlugin}
      >
        <PluginAndSoundText track={track} plugins={plugins} /> ({shown.byName})
      </NotRunningPlugin>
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
