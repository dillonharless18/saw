import { useState, type RefObject } from "react";

import { dismissingOnClick, dismissingOnEscape, useKeysBackToOpener, type Dismiss } from "../givingKeysBack";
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

function EnlargedPicture({ picture, onClose }: { picture: Picture; onClose: Dismiss }) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Picture"
      className="chat-picture-large"
      onClick={dismissingOnClick(onClose)}
      onKeyDown={dismissingOnEscape(onClose)}
    >
      <img src={pictureSource(picture)} alt="Picture" />
      <button
        type="button"
        className="chat-picture-remove"
        aria-label="Close picture"
        autoFocus
        onClick={(event) => {
          event.stopPropagation();
          dismissingOnClick(onClose)(event);
        }}
      >
        ×
      </button>
    </div>
  );
}

export interface EnlargedLook {
  lastOpened: Picture | null;
  isOpen: boolean;
  opener: RefObject<HTMLButtonElement | null>;
  enlarge(picture: Picture): void;
  dismiss: Dismiss;
  forget(): void;
}

export function useEnlargedLook(): EnlargedLook {
  const [lastOpened, setLastOpened] = useState<Picture | null>(null);
  const [isOpen, setIsOpen] = useState(false);
  const { opener, dismiss } = useKeysBackToOpener(() => setIsOpen(false));
  const enlarge = (picture: Picture) => {
    setLastOpened(picture);
    setIsOpen(true);
  };
  const forget = () => {
    setLastOpened(null);
    setIsOpen(false);
  };
  return { lastOpened, isOpen, opener, enlarge, dismiss, forget };
}

export function EnlargedLookPicture({ look }: { look: EnlargedLook }) {
  return look.isOpen && look.lastOpened && <EnlargedPicture picture={look.lastOpened} onClose={look.dismiss} />;
}

export function LookedAtWindow({ pictures, look }: { pictures: readonly Picture[] | undefined; look: EnlargedLook }) {
  if (!pictures || pictures.length === 0) return null;
  return (
    <div className="chat-looked">
      {pictures.map((picture, place) => (
        <button
          key={pictureKey(picture, place)}
          ref={picture === look.lastOpened ? look.opener : undefined}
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

export function SentPictures({ pictures }: { pictures: readonly Picture[] | undefined }) {
  const [enlarged, setEnlarged] = useState<number | null>(null);
  if (!pictures || pictures.length === 0) return null;
  const shown = enlarged === null ? undefined : pictures[enlarged];
  return (
    <div className="chat-pictures">
      {pictures.map((picture, place) => (
        <button key={pictureKey(picture, place)} type="button" className="chat-picture" aria-label={`Enlarge picture ${place + 1}`} onClick={() => setEnlarged(place)}>
          <img src={pictureSource(picture)} alt="" />
        </button>
      ))}
      {shown && <EnlargedPicture picture={shown} onClose={() => setEnlarged(null)} />}
    </div>
  );
}
