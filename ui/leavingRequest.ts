export type LeavingRequest = {
  readonly goAhead: () => void;
  readonly callOff: () => void;
  readonly shown: () => void;
};

const nothingToCallOff = () => {};
const nothingToTell = () => {};

export function leavingRequest(
  goAhead: () => void,
  callOff: () => void = nothingToCallOff,
  shown: () => void = nothingToTell,
): LeavingRequest {
  return { goAhead, callOff, shown };
}

export function askedToLeave(already: LeavingRequest | null, request: LeavingRequest): LeavingRequest {
  return already ?? request;
}
