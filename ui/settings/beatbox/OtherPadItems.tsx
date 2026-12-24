import { padShown } from "./teaching";

interface OtherPadItemsProps {
  pads: readonly string[];
  on: string;
  heading: string;
  words(pad: string): string;
  onPad(pad: string): void;
}

export function OtherPadItems({ pads, on, heading, words, onPad }: OtherPadItemsProps) {
  return (
    <div role="group" aria-label={heading} className="pad-choices">
      <div className="pad-choices-heading" aria-hidden="true">
        {heading}
      </div>
      {pads
        .filter((pad) => pad !== on)
        .map((pad) => (
          <button key={pad} type="button" role="menuitem" aria-label={words(pad)} onClick={() => onPad(pad)}>
            {padShown(pad)}
          </button>
        ))}
    </div>
  );
}
