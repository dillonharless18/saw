import type { ReactNode } from "react";

export interface StripSections {
  heading: string;
  effects?: ReactNode;
  sends?: ReactNode;
  out?: ReactNode;
  pan?: ReactNode;
  fader?: ReactNode;
  switches?: ReactNode;
  note?: ReactNode;
  name: ReactNode;
}

const Heading = ({ words }: { words: string }) => (
  <span className="mix-strip-heading" aria-hidden="true">
    {words}
  </span>
);

export function StripLayout({ heading, effects, sends, out, pan, fader, switches, note, name }: StripSections) {
  return (
    <>
      <div className="mix-strip-effects">
        <Heading words={heading} />
        {effects}
      </div>
      <div className="mix-strip-sends">
        {sends !== undefined && <Heading words="Sends" />}
        {sends}
      </div>
      <div className="mix-strip-out">
        {out !== undefined && <Heading words="Out" />}
        {out}
      </div>
      <div className="mix-strip-pan">{pan}</div>
      <div className="mix-strip-fader">{fader}</div>
      <div className="mix-strip-switches">{switches}</div>
      {note}
      <div className="mix-strip-foot">
        <span className="mix-strip-colour" aria-hidden="true" />
        {name}
      </div>
    </>
  );
}
