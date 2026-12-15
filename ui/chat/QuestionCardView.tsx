import { useState, type FormEvent } from "react";

import { currentQuestion, isUnanswered, type Answer, type Question, type QuestionCard } from "../model/questions";

const NOT_ANSWERED = "Not answered";

const answerShown = (answer: Answer) => (isUnanswered(answer) ? NOT_ANSWERED : answer.said);

export function QuestionCards({ cards, onAnswer }: { cards: readonly QuestionCard[] | undefined; onAnswer: ((answer: Answer) => void) | null }) {
  return cards?.map((card, place) => <QuestionCardView key={place} card={card} onAnswer={onAnswer} />);
}

function QuestionCardView({ card, onAnswer }: { card: QuestionCard; onAnswer: ((answer: Answer) => void) | null }) {
  const asking = currentQuestion(card);
  return (
    <div role="group" aria-label="Claude asks" className="question-card">
      {card.answers.map((answer, place) => (
        <div key={place} className="question-answered">
          <p className="muted small">{card.questions[place].question}</p>
          <p className={isUnanswered(answer) ? "muted" : undefined}>{answerShown(answer)}</p>
        </div>
      ))}
      {asking && onAnswer && <Asking key={card.answers.length} question={asking} onAnswer={onAnswer} />}
    </div>
  );
}

function Asking({ question, onAnswer }: { question: Question; onAnswer(answer: Answer): void }) {
  const [other, setOther] = useState("");
  const sendOther = (event: FormEvent) => {
    event.preventDefault();
    if (other.trim()) onAnswer({ how: "typed", said: other.trim() });
  };
  return (
    <>
      <p>
        <strong>{question.question}</strong>
      </p>
      <div className="question-choices">
        {question.choices.map((choice, place) => (
          <button key={place} type="button" className="question-choice" onClick={() => onAnswer({ how: "chose", said: choice.label })}>
            <span className="question-label">
              {choice.label}
              {choice.recommended && <span className="question-recommended">Recommended</span>}
            </span>
            {choice.line && <span className="muted small">{choice.line}</span>}
          </button>
        ))}
      </div>
      <form className="question-other" onSubmit={sendOther}>
        <input aria-label="Other…" placeholder="Other…" value={other} onChange={(event) => setOther(event.target.value)} />
        <button type="submit" disabled={!other.trim()}>
          Answer
        </button>
      </form>
    </>
  );
}
