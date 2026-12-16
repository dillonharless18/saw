import type { WindowShows } from "./openingState";

export function OpeningScreen({ screen }: { readonly screen: WindowShows }) {
  if (screen.kind === "project") return null;
  if (screen.kind === "blank")
    return (
      <div className="opening-screen" aria-busy="true">
        <p role="status" />
      </div>
    );
  const { name, words, progress } = screen;
  return (
    <div className="opening-screen">
      <div className="opening-screen-card">
        <h1>{name}</h1>
        {progress ? (
          <progress aria-label="Plugins started" value={progress.started} max={progress.of} />
        ) : (
          <div className="opening-spinner" role="progressbar" aria-label="Opening" />
        )}
        <p role="status">{words}</p>
      </div>
    </div>
  );
}
