export const MIC_REFUSED = "SAW can't hear the microphone: allow it in System Settings, Privacy, Microphone";
export const NO_MICROPHONE = "No microphone found";
export const USE_HEADPHONES = "Use headphones: the mic hears your speakers";
export const VOICE_NOTICES = [MIC_REFUSED, NO_MICROPHONE, USE_HEADPHONES];

export const HEADPHONES_TOLD = "saw.headphonesTold";

type Remembered = Pick<Storage, "getItem" | "setItem">;

function appStorage(): Remembered | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export function headphonesToBeTold(remembered: Remembered | null = appStorage()): boolean {
  try {
    if (remembered === null || remembered.getItem(HEADPHONES_TOLD) !== null) return false;
    remembered.setItem(HEADPHONES_TOLD, "yes");
    return true;
  } catch {
    return false;
  }
}
