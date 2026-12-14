export const SOUND_STOPPED = "Sound has stopped: the Mac's sound output went away or stopped working. SAW plays again when the Mac has a sound output; if it doesn't, quit SAW and open it again.";

export const noticeShown = (notice: string | null, soundStopped: boolean): string | null => notice ?? (soundStopped ? SOUND_STOPPED : null);
