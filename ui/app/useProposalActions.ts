import { useCallback, type Dispatch, type RefObject, type SetStateAction } from "react";

import { isBringBackRefused, type Bridge, type Hearing, type ProjectView, type ProposalView, type TrackId } from "../bridge";
import type { AcceptedProposal } from "../chat/ChatPanel";
import type { BarSpan } from "../chat/someBars";
import { acceptedStep, changedRows, isPickedAlready, leftOutNames, takesNothing } from "../chat/entries";
import { messageOf } from "../errors";
import { cleared, said, type Tell } from "../notice";
import type { EditResults } from "./useEditResults";

const BRING_BACK_REFUSED = "bring back refused";
const BRING_BACK_FAILED = "bring back failed";

export interface ProposalShell {
  readonly bridge: Bridge;
  readonly proposal: ProposalView | null;
  readonly claudeBusy: boolean;
  readonly stepAnUndoWouldUndo: RefObject<number | undefined>;
  readonly show: EditResults["show"];
  readonly setAcceptedProposals: Dispatch<SetStateAction<AcceptedProposal[]>>;
  readonly setWhole: (sent: ProjectView) => void;
  readonly tell: Tell;
}

export function useProposalActions({ bridge, proposal, claudeBusy, stepAnUndoWouldUndo, show, setAcceptedProposals, setWhole, tell }: ProposalShell) {
  const acceptProposal = useCallback(() => {
    if (!proposal || claudeBusy || takesNothing(proposal)) return;
    const { id } = proposal;
    const newestStepBefore = stepAnUndoWouldUndo.current;
    show(bridge.acceptProposal(id), ({ accepted, variation, notes, project, tracks }) => {
      if (!accepted || project.proposal?.id === id) return;
      const step = acceptedStep(newestStepBefore, project.doneSteps);
      setAcceptedProposals((all) => [...all, { id, variation, added: notes.length, step, tracks: changedRows(tracks), leftOut: leftOutNames(tracks) }]);
    });
  }, [bridge, claudeBusy, proposal, show]);

  const rejectProposal = useCallback(() => {
    if (!proposal) return;
    bridge
      .rejectProposal()
      .then(setWhole)
      .catch((error) => console.error("reject failed:", error));
  }, [bridge, proposal]);

  const bringBack = useCallback(
    (id: number) =>
      bridge.bringBack(id).then(
        ({ project }) => {
          setWhole(project);
          tell(cleared(BRING_BACK_REFUSED));
          return project;
        },
        (error) => {
          tell(isBringBackRefused(error) ? said(BRING_BACK_REFUSED, error.shown) : said(BRING_BACK_FAILED, messageOf(error)));
          return null;
        },
      ),
    [bridge],
  );

  const hear = useCallback(
    (side: Hearing) => {
      if (!proposal || proposal.hearing === side) return;
      bridge
        .hear(side)
        .then(setWhole)
        .catch((error) => console.error("could not switch what is playing:", error));
    },
    [bridge, proposal],
  );

  const pickVariation = useCallback(
    (trackId: TrackId | null, index: number) => {
      if (!proposal || index >= proposal.variations.length) return;
      if (isPickedAlready(proposal, trackId, index) && proposal.hearing === "proposal") return;
      bridge
        .pickVariation(proposal.id, trackId, index)
        .then(setWhole)
        .catch((error) => console.error("could not switch variation:", error));
    },
    [bridge, proposal],
  );

  const leaveOut = useCallback(
    (trackId: TrackId, leftOut: boolean) => {
      if (!proposal) return;
      bridge
        .leaveOut(proposal.id, trackId, leftOut)
        .then(setWhole)
        .catch((error) => console.error("could not leave the track out:", error));
    },
    [bridge, proposal],
  );

  const onlyBars = useCallback(
    (bars: BarSpan | null) => {
      if (!proposal) return;
      bridge
        .takeOnlyBars(proposal.id, bars)
        .then(setWhole)
        .catch((error) => console.error("could not mark the bars:", error));
    },
    [bridge, proposal],
  );

  return { acceptProposal, rejectProposal, bringBack, hear, pickVariation, leaveOut, onlyBars };
}
