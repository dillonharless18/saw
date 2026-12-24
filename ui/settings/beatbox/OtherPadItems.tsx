interface OtherPadItemsProps {
  pads: readonly string[];
  on: string;
  words(pad: string): string;
  onPad(pad: string): void;
}

export function OtherPadItems({ pads, on, words, onPad }: OtherPadItemsProps) {
  return pads
    .filter((pad) => pad !== on)
    .map((pad) => (
      <button key={pad} type="button" role="menuitem" onClick={() => onPad(pad)}>
        {words(pad)}
      </button>
    ));
}
