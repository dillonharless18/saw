export interface Place {
  left: number;
  top: number;
}

export interface Size {
  width: number;
  height: number;
}

const within = (wanted: number, room: number) => Math.min(Math.max(0, room), Math.max(0, wanted));

export const placedWithin = (wanted: Place, size: Size, viewport: Size): Place => ({
  left: within(wanted.left, viewport.width - size.width),
  top: within(wanted.top, viewport.height - size.height),
});
