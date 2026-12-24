import { KEYS, song, sceneOf } from "../sceneParts";

export const shows = "The song with Keys showing, the track list dragged to 400 px and the chat to 460 px. Drag either pane's edge, double-click it, or focus it and press the arrows, to resize it.";

export const scene = (name: string) => sceneOf(name, song(KEYS, { paneWidths: { trackList: 400, chat: 460 } }));
