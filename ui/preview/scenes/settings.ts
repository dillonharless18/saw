import { newProject, sceneOf } from "../sceneParts";

export const shows = "No API key kept, so the chat shows the key form.";

export const scene = (name: string) => sceneOf(name, newProject, { apiKey: null });
