import type { OpeningScreen as Shown } from "./openingState";

export function OpeningScreen({ screen }: { readonly screen: Shown }) {
  if (screen.kind === "project") return null;
  if (screen.kind === "blank") return <div className="opening-screen" />;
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
