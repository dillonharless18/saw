import { useState } from "react";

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

function EnlargedPicture({ picture, onClose }: { picture: Picture; onClose(): void }) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Picture"
      className="chat-picture-large"
      onClick={onClose}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        onClose();
      }}
    >
      <img src={pictureSource(picture)} alt="Picture" />
      <button
        type="button"
        className="chat-picture-remove"
        aria-label="Close picture"
        autoFocus
        onClick={(event) => {
          event.stopPropagation();
          onClose();
        }}
      >
        ×
      </button>
    </div>
  );
}

export function LookedAtWindow({ pictures }: { pictures: readonly Picture[] | undefined }) {
  const [enlarged, setEnlarged] = useState<number | null>(null);
  if (!pictures || pictures.length === 0) return null;
  const shown = enlarged === null ? undefined : pictures[enlarged];
  return (
    <div className="chat-looked">
      {pictures.map((picture, place) => (
        <button key={pictureKey(picture, place)} type="button" className="chat-looked-line" onClick={() => setEnlarged(place)}>
          Claude looked at the window
        </button>
      ))}
      {shown && <EnlargedPicture picture={shown} onClose={() => setEnlarged(null)} />}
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
