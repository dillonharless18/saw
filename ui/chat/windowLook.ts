import { roomFor, type Picture } from "./pictures";
import type { ReadPicture } from "./readPicture";

export const NO_ROOM_FOR_THE_WINDOW =
  "Not looked: this conversation carries as many pictures as it can. Tell the user that clearing the chat makes room.";

const WINDOW_FILE_NAME = "SAW's window.png";

export async function windowLooked(shot: Blob, read: ReadPicture, held: readonly Picture[]): Promise<Picture> {
  const looked = await read(new File([shot], WINDOW_FILE_NAME, { type: "image/png" }));
  if ("refused" in looked) throw new Error(looked.refused);
  if (roomFor(held, [looked.picture]).refused) throw new Error(NO_ROOM_FOR_THE_WINDOW);
  return looked.picture;
}
