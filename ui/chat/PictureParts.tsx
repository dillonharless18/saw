import { createContext, use, useState, type RefObject } from "react";

import { DrawnOverTheWindow, useReportedUp, type ReportUp } from "../drawnOverTheWindow";
import { dismissingOnClick, dismissingOnEscape, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
import { useSteady } from "../useSteady";
import { pictureSource, type Picture } from "./pictures";

const pictureKey = (picture: Picture, place: number) => `${place}:${picture.data.length}:${picture.data.slice(-16)}`;

export function PicturesAboveTheBox({ pictures, onRemove }: { pictures: readonly Picture[]; onRemove(place: number): void }) {
  if (pictures.length === 0) return null;
  return (
    <div role="group" aria-label="Pictures in your message" className="chat-pictures">
      {pictures.map((picture, place) => (
        <div key={pictureKey(picture, place)} className="chat-picture">
          <img src={pictureSource(picture)} alt={`Picture ${place + 1}`} />
          <button type="button" className="chat-picture-remove" aria-label="Remove picture" onClick={() => onRemove(place)}>
            ×
          </button>
        </div>
      ))}
    </div>
  );
}

export const PictureUpReport = createContext<ReportUp>(() => {});

export function usePictureUpReport(onPictureUp: ReportUp | undefined): ReportUp {
  return useSteady((up: boolean) => onPictureUp?.(up));
}

function EnlargedPicture({ picture, onClose }: { picture: Picture; onClose: Dismiss }) {
  const closeWithTheCover: Dismiss = useReportedUp(use(PictureUpReport), onClose);
  const closeWithoutTheGround = (event: React.MouseEvent) => {
    event.stopPropagation();
    dismissingOnClick(closeWithTheCover)(event);
  };
  return (
    <DrawnOverTheWindow>
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Picture"
        className="chat-picture-large"
        onClick={dismissingOnClick(closeWithTheCover)}
        onKeyDown={dismissingOnEscape(closeWithTheCover)}
      >
        <img src={pictureSource(picture)} alt="Picture" />
        <button
          type="button"
          className="chat-picture-remove"
          aria-label="Close picture"
          autoFocus
          onClick={closeWithoutTheGround}
        >
          ×
        </button>
      </div>
    </DrawnOverTheWindow>
  );
}

interface Looked {
  picture: Picture | null;
  open: boolean;
}

const NOTHING_LOOKED: Looked = { picture: null, open: false };

export interface EnlargedLook {
  looked: Looked;
  opener: RefObject<HTMLButtonElement | null>;
  enlarge(picture: Picture): void;
  dismiss: Dismiss;
  forget(): void;
}

export function useEnlargedLook(): EnlargedLook {
  const [looked, setLooked] = useState<Looked>(NOTHING_LOOKED);
  const { opener, dismiss } = useKeysBackToOpener(() => setLooked((now) => ({ ...now, open: false })));
  return {
    looked,
    opener,
    enlarge: (picture) => setLooked({ picture, open: true }),
    dismiss,
    forget: () => setLooked(NOTHING_LOOKED),
  };
}

export function EnlargedLookPicture({ look }: { look: EnlargedLook }) {
  const { picture, open } = look.looked;
  if (!open || !picture) return null;
  return <EnlargedPicture picture={picture} onClose={look.dismiss} />;
}

export function LookedAtWindow({ pictures, look }: { pictures: readonly Picture[] | undefined; look: EnlargedLook }) {
  if (!pictures || pictures.length === 0) return null;
  return (
    <div className="chat-looked">
      {pictures.map((picture, place) => (
        <button
          key={pictureKey(picture, place)}
          ref={picture === look.looked.picture ? look.opener : undefined}
          type="button"
          className="chat-looked-line"
          onClick={() => look.enlarge(picture)}
        >
          Claude looked at the window
        </button>
      ))}
    </div>
  );
}

interface Enlarged {
  place: number | null;
  open: boolean;
}

const NONE_ENLARGED: Enlarged = { place: null, open: false };

export function SentPictures({ pictures }: { pictures: readonly Picture[] | undefined }) {
  const [enlarged, setEnlarged] = useState<Enlarged>(NONE_ENLARGED);
  const { opener, dismiss } = useKeysBackToOpener(() => setEnlarged((now) => ({ ...now, open: false })));
  if (!pictures || pictures.length === 0) return null;
  const shown = enlarged.open && enlarged.place !== null ? pictures[enlarged.place] : undefined;
  return (
    <div className="chat-pictures">
      {pictures.map((picture, place) => (
        <button
          key={pictureKey(picture, place)}
          ref={place === enlarged.place ? opener : undefined}
          type="button"
          className="chat-picture"
          aria-label={`Enlarge picture ${place + 1}`}
          onClick={() => setEnlarged({ place, open: true })}
        >
          <img src={pictureSource(picture)} alt="" />
        </button>
      ))}
      {shown && <EnlargedPicture picture={shown} onClose={dismiss} />}
    </div>
  );
}
