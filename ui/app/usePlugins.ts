import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { Bridge, PluginStopped, PluginsTold, ProjectView, TrackId } from "../bridge";
import { messageOf } from "../errors";
import { answered, askFailed, asking, NOTHING_HELD_YET, ofTheProjectShown, shownOf, told } from "./pluginsOfTheProject";
import { emptied, said, type Tell } from "../notice";

const PLUGINS = "plugins";
const KNOB_FOLLOWS = "plugin knob follows";
const PLUGIN_STOPPED = "plugin stopped";

export interface PluginsShell {
  readonly bridge: Bridge;
  readonly setWhole: (sent: ProjectView) => void;
  readonly tell: Tell;
  readonly projectsOpened: number;
}

export function usePlugins({ bridge, setWhole, tell, projectsOpened }: PluginsShell) {
  const [stoppedTold, setStoppedTold] = useState<PluginStopped | null>(null);
  const [held, setHeld] = useState(NOTHING_HELD_YET);
  const asks = useRef(0);
  const sayWhyNot = useCallback((error: unknown) => tell(said(PLUGINS, messageOf(error))), [tell]);

  useEffect(() => bridge.onPluginStopped(setStoppedTold), [bridge]);
  useEffect(() => bridge.onPluginEdited(setWhole), [bridge]);
  useEffect(() => bridge.onPluginKnobFollows((words) => tell(said(KNOB_FOLLOWS, words))), [bridge]);
  const take = useCallback((view: PluginsTold) => setHeld((now) => told(now, view)), []);
  useEffect(() => bridge.onPluginsChanged(take), [bridge]);
  useEffect(() => {
    asks.current += 1;
    const ask = asks.current;
    setHeld((now) => asking(now, ask, projectsOpened));
    bridge
      .plugins()
      .then((answer) => setHeld((now) => answered(now, ask, answer)))
      .catch((error) => {
        setHeld((now) => askFailed(now, ask));
        sayWhyNot(error);
      });
  }, [bridge, projectsOpened]);
  const rescanPlugins = useCallback(() => {
    bridge
      .rescanPlugins()
      .then(take)
      .catch(sayWhyNot);
  }, [bridge]);
  const openPlugin = useCallback(
    (trackId: number) => {
      bridge.openPluginWindow(trackId).catch(sayWhyNot);
    },
    [bridge],
  );
  const restartTrackPlugin = useCallback(
    (trackId: TrackId) => {
      bridge.restartPlugin({ strip: "track", track: trackId }).catch(sayWhyNot);
    },
    [bridge],
  );
  const restartPlugin = useCallback(
    (stopped: PluginStopped) => {
      setStoppedTold(null);
      tell(emptied);
      const { notice: _notice, project: _project, ...of } = stopped;
      bridge.restartPlugin(of).catch(sayWhyNot);
    },
    [bridge],
  );

  const plugins = useMemo(() => shownOf(held, projectsOpened), [held, projectsOpened]);
  const pluginStopped = ofTheProjectShown(stoppedTold, held, projectsOpened);
  useEffect(() => {
    if (pluginStopped !== null) tell(said(PLUGIN_STOPPED, pluginStopped.notice, { type: "restart", stopped: pluginStopped }));
  }, [pluginStopped]);

  return { plugins, pluginStopped, rescanPlugins, openPlugin, restartTrackPlugin, restartPlugin };
}
