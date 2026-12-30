import { useCallback, type RefObject } from "react";

import { trackNameOf } from "../appView";
import { importPlace } from "../audioImport";
import type { AudioPicked, Sound, TrackView } from "../bridge";
import { commandStep } from "../handStep";
import { said, type Tell } from "../notice";
import { pluginPicked, soundPicked, type SoundChoice } from "../soundMenu";
import type { TrackColour } from "../trackColours";
import type { LatestRef } from "./latest";
import type { EditResults } from "./useEditResults";
import { TRACK_DELETED } from "./useEditResults";

const TRACK_NOT_ADDED = "Could not add a track";
const AUDIO_NOT_IMPORTED = "Could not import the audio";
const TRACK_NOT_RENAMED = "Could not rename the track";
const TRACK_NOT_COLOURED = "Could not change the track's colour";
const AI_NOT_KEPT_OUT = "Could not switch Keep AI Out";
const TRACK_NOT_DELETED = "Could not delete the track";
const TRACK_NOT_DUPLICATED = "Could not duplicate the track";
const TRACK_NOT_MOVED = "Could not move the track";
const SOUND_NOT_CHANGED = "Could not change the sound";
const GLIDE_NOT_CHANGED = "Could not change the glide time";

export interface TrackActionsShell {
  readonly latest: LatestRef;
  readonly playheadNow: RefObject<number>;
  readonly handStep: EditResults["handStep"];
  readonly showOrSay: EditResults["showOrSay"];
  readonly stepOrSay: EditResults["stepOrSay"];
  readonly editOrSay: EditResults["editOrSay"];
  readonly chooseTrack: (trackId: number) => void;
  readonly rescanPlugins: () => void;
  readonly withFile: (work: () => Promise<void>) => void;
  readonly pickAudio: () => Promise<AudioPicked | null>;
  readonly tell: Tell;
}

export function useTrackActions({ latest, playheadNow, handStep, showOrSay, stepOrSay, editOrSay, chooseTrack, rescanPlugins, withFile, pickAudio, tell }: TrackActionsShell) {
  const addTrack = useCallback(
    (sound: Sound) => {
      void showOrSay(handStep({ type: "addTrack", sound }), TRACK_NOT_ADDED, (added) => {
        const track = added.project.tracks.at(-1);
        if (track) chooseTrack(track.id);
      });
    },
    [handStep, showOrSay, chooseTrack],
  );

  const importAudio = () =>
    withFile(async () => {
      const picked = await pickAudio();
      const { whole, shownTrack } = latest.current;
      if (picked === null || whole === null) return;
      const { trackId, bar } = importPlace(whole, shownTrack, playheadNow.current);
      await showOrSay(handStep({ type: "importAudio", pick: picked.pick, trackId, bar }), AUDIO_NOT_IMPORTED, (made) => {
        const added = made.project.tracks.at(-1);
        if (trackId === null && added) chooseTrack(added.id);
      });
    });

  const setTrackColour = useCallback(
    (trackId: number, colour: TrackColour) => editOrSay({ type: "setTrackColour", trackId, colour }, TRACK_NOT_COLOURED),
    [editOrSay],
  );

  const keepAiOut = useCallback(
    (trackId: number, locked: boolean) => editOrSay({ type: "setTrackLocked", trackId, locked }, AI_NOT_KEPT_OUT),
    [editOrSay],
  );

  const renameTrack = useCallback(
    (trackId: number, name: string) => editOrSay({ type: "renameTrack", trackId, name }, TRACK_NOT_RENAMED),
    [editOrSay],
  );

  const moveTrack = useCallback(
    (trackId: number, place: number) => editOrSay({ type: "moveTrack", trackId, place }, TRACK_NOT_MOVED),
    [editOrSay],
  );

  const setTrackSound = useCallback(
    (track: TrackView, choice: SoundChoice) => {
      if (choice.kind === "rescan") return rescanPlugins();
      const step = choice.kind === "sound" ? soundPicked(track, choice.sound) : pluginPicked(track, choice.id);
      void stepOrSay(step, SOUND_NOT_CHANGED);
    },
    [stepOrSay, rescanPlugins],
  );

  const setGlideTime = useCallback(
    (trackId: number, ms: number) => {
      void editOrSay({ type: "setGlideTime", trackId, ms }, GLIDE_NOT_CHANGED);
    },
    [editOrSay],
  );

  const duplicateTrack = useCallback(
    (trackId: number) => {
      void stepOrSay({ type: "duplicateTrack", trackId }, TRACK_NOT_DUPLICATED);
    },
    [stepOrSay],
  );

  const deleteTrack = useCallback(
    (trackId: number) => {
      const name = trackNameOf(latest.current.whole, trackId);
      void showOrSay(handStep(commandStep({ type: "removeTrack", trackId })), TRACK_NOT_DELETED, () =>
        tell(said(TRACK_DELETED, `Deleted “${name}”. ⌘Z brings it back.`)),
      );
    },
    [handStep, showOrSay],
  );

  return { addTrack, importAudio, setTrackColour, keepAiOut, renameTrack, moveTrack, setTrackSound, setGlideTime, duplicateTrack, deleteTrack };
}
