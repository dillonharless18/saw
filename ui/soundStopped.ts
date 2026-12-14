import { clearedIf } from "./appView";

export const SOUND_STOPPED = "Sound has stopped: the Mac's sound output changed or stopped working. Quit SAW and open it again to bring the sound back.";

export const noticeWhenTheSound = (stopped: boolean) => (stopped ? () => SOUND_STOPPED : clearedIf(SOUND_STOPPED));
