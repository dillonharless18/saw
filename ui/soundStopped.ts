export const SOUND_STOPPED = "Sound has stopped: the Mac's sound output went away or stopped working. Quit SAW and open it again to bring the sound back.";

export const noticeShown = (notice: string | null, soundStopped: boolean): string | null => notice ?? (soundStopped ? SOUND_STOPPED : null);
