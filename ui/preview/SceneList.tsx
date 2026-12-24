import { SCENE_NAMES, sceneShows } from "./scenes";

export function SceneList({ asked }: { asked: string | null }) {
  return (
    <main className="dialog" aria-label="Preview scenes">
      <strong>SAW's browser preview</strong>
      {asked !== null && <p className="muted small">There is no scene called “{asked}”.</p>}
      <ul>
        {SCENE_NAMES.map((name) => (
          <li key={name}>
            <a href={`?scene=${name}`}>{name}</a> <span className="muted small">{sceneShows(name)}</span>
          </li>
        ))}
      </ul>
    </main>
  );
}
