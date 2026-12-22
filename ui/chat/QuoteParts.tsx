import type { Speaker } from "./entries";
import { FormattedReply } from "./FormattedReply";
import type { MessagePart } from "./quotes";
import type { Offered } from "./quoteSelection";

const partKey = (part: MessagePart, place: number) => `${place}:${"quote" in part ? "quote" : "written"}`;

function Part({ part }: { part: MessagePart }) {
  return "quote" in part ? <blockquote className="chat-quote">{part.quote.text}</blockquote> : <p data-written>{part.written}</p>;
}

function ClaudesWords({ text }: { text: string }) {
  return <FormattedReply text={text} quotable />;
}

export function SaidText({ from, text }: { from: Speaker; text: string }) {
  return from === "claude" ? <ClaudesWords text={text} /> : text;
}

export function SentParts({ parts }: { parts: readonly MessagePart[] }) {
  return parts.map((part, place) => <Part key={partKey(part, place)} part={part} />);
}

export function QuotedAboveTheBox({ parts, onRemove }: { parts: readonly MessagePart[]; onRemove(place: number): void }) {
  if (parts.length === 0) return null;
  return (
    <div role="group" aria-label="Quoted in your message" className="chat-quoted">
      {parts.map((part, place) => (
        <div key={partKey(part, place)} className="chat-quoted-part">
          <Part part={part} />
          <button type="button" className="chat-quoted-remove" aria-label={"quote" in part ? "Remove quote" : "Remove these words"} onClick={() => onRemove(place)}>
            ×
          </button>
        </div>
      ))}
    </div>
  );
}

export function ReplyButton({ offered, onReply }: { offered: Offered | null; onReply(): void }) {
  if (!offered) return null;
  return (
    <button type="button" className="chat-reply-to" style={{ position: "fixed", top: offered.at.top, left: offered.at.left }} onMouseDown={(event) => event.preventDefault()} onClick={onReply}>
      Reply
    </button>
  );
}
