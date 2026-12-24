import { useCallback, useEffect } from "react";

import { gridLabel } from "../appView";
import type { Bridge, ProjectView, Selected, TrackId } from "../bridge";
import { answerTo } from "../editorAsked";
import { withFailureWords } from "../errors";
import type { Shown } from "../pianoRoll/frameState";
import { appSettingsCallsFor, settingsCallsFor } from "../settingsCalls";
import { planView, type ViewChange, type ViewChanged, type ViewPlan } from "../viewChange";
import { viewToPlan } from "../viewLookup";
import type { LatestRef } from "./latest";

export interface EditorAnswersShell {
  readonly bridge: Bridge;
  readonly latest: LatestRef;
  readonly chooseTrack: (trackId: TrackId) => void;
  readonly requestView: (show: Shown) => void;
  readonly setPicked: (selected: Selected) => void;
  readonly setWhole: (sent: ProjectView) => void;
}

export function useEditorAnswers({ bridge, latest, chooseTrack, requestView, setPicked, setWhole }: EditorAnswersShell) {
  const pickAtOnce = useCallback((selected: Selected) => {
    setPicked(selected);
    latest.current.onScreen = { ...latest.current.onScreen, selected };
  }, []);

  const showAtOnce = useCallback(
    (trackId: TrackId) => {
      chooseTrack(trackId);
      latest.current = { ...latest.current, shownTrack: trackId, onScreen: { ...latest.current.onScreen, showing: trackId } };
    },
    [chooseTrack],
  );

  const showPlannedView = useCallback(
    (plan: ViewPlan) => {
      if (plan.showTrack !== null) showAtOnce(plan.showTrack);
      const range = plan.range;
      if (range !== null) requestView(range);
      if (plan.selection !== null) pickAtOnce(plan.selection);
    },
    [showAtOnce, requestView, pickAtOnce],
  );

  const changeView = useCallback(
    async (change: ViewChange): Promise<ViewChanged> => {
      const { whole: now, shownTrack, onScreen } = latest.current;
      if (!now) throw new Error("nothing was changed: no project is open");
      const plan = planView(await viewToPlan(change, now, shownTrack, bridge), now, shownTrack, onScreen.selected, gridLabel);
      const told = plan.selectionToTell === null ? [] : [(await bridge.selectionInWords(plan.selectionToTell)).trim()];
      let shown = now;
      for (const set of settingsCallsFor(plan, bridge)) {
        const before = shown;
        shown = await withFailureWords("nothing more was changed", () => set(before));
        setWhole(shown);
      }
      for (const { notChanged, set } of appSettingsCallsFor(plan, bridge)) await withFailureWords(notChanged, set);
      showPlannedView(plan);
      return { done: [...plan.done, ...told], selection: plan.selection, ...(plan.colours && { colours: plan.colours }) };
    },
    [bridge, showPlannedView],
  );

  useEffect(
    () =>
      bridge.onEditorAsked(({ id, ask }) => {
        void answerTo(ask, () => latest.current.onScreen, changeView).then((answer) => bridge.answerEditor(id, answer));
      }),
    [bridge, changeView],
  );

  return changeView;
}
