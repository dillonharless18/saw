export type Frames = (then: () => void) => () => void;

export const browserFrames: Frames = (then) => {
  const frame = requestAnimationFrame(() => then());
  return () => cancelAnimationFrame(frame);
};

export function onceDrawn(then: () => void, frames: Frames = browserFrames): () => void {
  let cancel = frames(() => {
    cancel = frames(then);
  });
  return () => cancel();
}
