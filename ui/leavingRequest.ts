export type LeavingRequest = {
  readonly goAhead: () => void;
  readonly callOff: () => void;
};

const nothingToCallOff = () => {};

export function leavingRequest(goAhead: () => void, callOff: () => void = nothingToCallOff): LeavingRequest {
  return { goAhead, callOff };
}

export function askedToLeave(already: LeavingRequest | null, request: LeavingRequest): LeavingRequest {
  return already ?? request;
}

export function askedToQuit(_already: LeavingRequest | null, request: LeavingRequest): LeavingRequest {
  return request;
}

export function cancelled(request: LeavingRequest | null): null {
  request?.callOff();
  return null;
}
