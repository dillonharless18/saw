import { Fragment, type ReactNode } from "react";

import type { KindOfChangeView, LyricsCard, ProposalView } from "../bridge";
import type { Answer } from "../model/questions";
import { ChecklistView } from "./ChecklistView";
import { leftWhenTheReplyEnded, NOTHING_UNCLAIMED, unlessEmpty, writtenButNotCarded, type AcceptedCard, type Cards, type ClosedCard, type ProposalLink, type SettingsChange, type Speaker, type UnclaimedCards } from "./entries";
import { ExportedCards } from "./ExportedCards";
import { LineOffersCards } from "./LineOffersCards";
import { LyricsCards, type LyricsEditing } from "./LyricsCardView";
import { LookedAtWindow, type EnlargedLook } from "./PictureParts";
import { ProposalCard, type ProposalAnswers } from "./ProposalCard";
import { QuestionCards } from "./QuestionCardView";

export interface CardsAt {
  kinds: readonly KindOfChangeView[];
  open: ProposalView | null;
  answers: ProposalAnswers;
  inRoll: boolean;
  lyrics: readonly LyricsCard[];
  settingsCard(changes: readonly SettingsChange[]): ReactNode;
  rememberCards(ids: readonly number[] | undefined): ReactNode;
  coloursCards(ids: readonly number[] | undefined): ReactNode;
  onShowInFinder(path: string): void;
  look: EnlargedLook;
}

export interface SettledCardsAt extends CardsAt {
  acceptedCard(id: number): AcceptedCard | undefined;
  closedCard(id: number): ClosedCard;
  onBringBack(id: number): void;
  lyricsEditing: LyricsEditing;
  stillWriting: boolean;
}

export interface LiveCardsAt extends CardsAt {
  carded: ReadonlySet<number>;
  onAnswer(answer: Answer): void;
}

type CardName = keyof UnclaimedCards;

interface CardKind<K extends CardName> {
  claimed(held: UnclaimedCards[K], carded: ReadonlySet<number>): Cards[K];
  settled(card: Cards[K], at: SettledCardsAt): ReactNode;
  live(held: UnclaimedCards[K], at: LiveCardsAt): ReactNode;
}

const notYetCarded = (proposal: ProposalLink | null, carded: ReadonlySet<number>): ProposalLink | undefined =>
  proposal !== null && !carded.has(proposal.id) ? proposal : undefined;

const CARD_KINDS: { [K in CardName]: CardKind<K> } = {
  checklist: {
    claimed: leftWhenTheReplyEnded,
    settled: (checklist) => <ChecklistView checklist={checklist} />,
    live: (checklist) => <ChecklistView checklist={checklist} />,
  },
  proposal: {
    claimed: notYetCarded,
    settled: (proposal, at) =>
      proposal && (
        <ProposalCard
          kinds={at.kinds}
          open={at.open?.id === proposal.id ? at.open : null}
          accepted={at.acceptedCard(proposal.id)}
          closed={at.closedCard(proposal.id)}
          onBringBack={() => at.onBringBack(proposal.id)}
          stillWriting={at.stillWriting}
          inRoll={at.inRoll}
          {...at.answers}
        />
      ),
    live: (proposal, at) =>
      at.open && writtenButNotCarded(at.open, proposal, at.carded) && <ProposalCard kinds={at.kinds} open={at.open} accepted={undefined} stillWriting inRoll={at.inRoll} {...at.answers} />,
  },
  settings: {
    claimed: unlessEmpty,
    settled: (changes, at) => at.settingsCard(changes ?? []),
    live: (changes, at) => at.settingsCard(changes),
  },
  lyrics: {
    claimed: unlessEmpty,
    settled: (ids, at) => <LyricsCards ids={ids} lyrics={at.lyrics} editing={at.lyricsEditing} />,
    live: (ids, at) => <LyricsCards ids={ids} lyrics={at.lyrics} />,
  },
  lineOffers: {
    claimed: unlessEmpty,
    settled: (offers, at) => <LineOffersCards offers={offers} lyrics={at.lyrics} onUse={at.lyricsEditing.onUseLine} />,
    live: (offers, at) => <LineOffersCards offers={offers} lyrics={at.lyrics} onUse={null} />,
  },
  questions: {
    claimed: unlessEmpty,
    settled: (cards) => <QuestionCards cards={cards} onAnswer={null} />,
    live: (cards, at) => <QuestionCards cards={cards} onAnswer={at.onAnswer} />,
  },
  remembered: {
    claimed: unlessEmpty,
    settled: (ids, at) => at.rememberCards(ids),
    live: (ids, at) => at.rememberCards(ids),
  },
  coloursCards: {
    claimed: unlessEmpty,
    settled: (ids, at) => at.coloursCards(ids),
    live: (ids, at) => at.coloursCards(ids),
  },
  lookedAt: {
    claimed: unlessEmpty,
    settled: (pictures, at) => <LookedAtWindow pictures={pictures} look={at.look} />,
    live: (pictures, at) => <LookedAtWindow pictures={pictures} look={at.look} />,
  },
  exported: {
    claimed: unlessEmpty,
    settled: (exported, at) => <ExportedCards exported={exported} onShowInFinder={at.onShowInFinder} />,
    live: (exported, at) => <ExportedCards exported={exported} onShowInFinder={at.onShowInFinder} />,
  },
};

const CARD_NAMES = Object.keys(CARD_KINDS) as CardName[];

const claimOne = <K extends CardName>(name: K, unclaimed: UnclaimedCards, carded: ReadonlySet<number>): Cards[K] =>
  CARD_KINDS[name].claimed(unclaimed[name], carded);

export function claimCards(
  from: Speaker,
  unclaimed: UnclaimedCards,
  carded: ReadonlySet<number>,
): { cards: Cards; left: UnclaimedCards } {
  if (from === "user") return { cards: {}, left: unclaimed };
  const cards = Object.fromEntries(CARD_NAMES.map((name) => [name, claimOne(name, unclaimed, carded)])) as Cards;
  return { cards, left: NOTHING_UNCLAIMED };
}

const settledCard = <K extends CardName>(name: K, cards: Cards, at: SettledCardsAt): ReactNode => CARD_KINDS[name].settled(cards[name], at);

const liveCard = <K extends CardName>(name: K, held: UnclaimedCards, at: LiveCardsAt): ReactNode => CARD_KINDS[name].live(held[name], at);

export function SettledCards({ cards, at }: { cards: Cards; at: SettledCardsAt }) {
  return CARD_NAMES.map((name) => <Fragment key={name}>{settledCard(name, cards, at)}</Fragment>);
}

export function LiveCards({ held, at }: { held: UnclaimedCards; at: LiveCardsAt }) {
  return CARD_NAMES.map((name) => <Fragment key={name}>{liveCard(name, held, at)}</Fragment>);
}
