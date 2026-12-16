import { useCallback, useEffect, useState } from "react";

import type { Bridge, PluginStopped, PluginsView, ProjectView, TrackId } from "../bridge";
import { messageOf } from "../errors";
import type { SetNotice } from "./setNotice";

const NO_PLUGINS_YET: PluginsView = { scanning: true, found: [], effects: [], missing: [], missingEffects: [], slowEffects: [], startingEffects: [], slowToStart: [], starting: [] };

export interface PluginsShell {
  readonly bridge: Bridge;
  readonly setWhole: (sent: ProjectView) => void;
  readonly setNotice: SetNotice;
}

export function usePlugins({ bridge, setWhole, setNotice }: PluginsShell) {
  const [pluginStopped, setPluginStopped] = useState<PluginStopped | null>(null);
  const [plugins, setPlugins] = useState<PluginsView>(NO_PLUGINS_YET);

  useEffect(
    () =>
      bridge.onPluginStopped((stopped) => {
        setPluginStopped(stopped);
        setNotice(stopped.notice);
      }),
    [bridge],
  );
  useEffect(() => bridge.onPluginEdited(setWhole), [bridge]);
  useEffect(() => {
    let changedSince = false;
    const unsubscribe = bridge.onPluginsChanged((changed) => {
      changedSince = true;
      setPlugins(changed);
    });
    bridge
      .plugins()
      .then((asked) => changedSince || setPlugins(asked))
      .catch((error) => setNotice(messageOf(error)));
    return unsubscribe;
  }, [bridge]);
  const rescanPlugins = useCallback(() => {
    bridge
      .rescanPlugins()
      .then(setPlugins)
      .catch((error) => setNotice(messageOf(error)));
  }, [bridge]);
  const openPlugin = useCallback(
    (trackId: number) => {
      bridge.openPluginWindow(trackId).catch((error) => setNotice(messageOf(error)));
    },
    [bridge],
  );
  const restartTrackPlugin = useCallback(
    (trackId: TrackId) => {
      bridge.restartPlugin({ strip: "track", track: trackId }).catch((error) => setNotice(messageOf(error)));
    },
    [bridge],
  );
  const restartPlugin = useCallback(
    (stopped: PluginStopped) => {
      setPluginStopped(null);
      setNotice(null);
      const { notice: _notice, ...of } = stopped;
      bridge.restartPlugin(of).catch((error) => setNotice(messageOf(error)));
    },
    [bridge],
  );

  return { plugins, pluginStopped, rescanPlugins, openPlugin, restartTrackPlugin, restartPlugin };
}
