import { useId, useRef } from "react";

import tauriConfig from "../../src-tauri/tauri.conf.json";
import { useFocusOnOpening } from "../useFocusOnOpening";
import type { Notice } from "./notices";

export const ABOUT_TITLE = "About SAW";

function builtFrom(commit: string | undefined): string | null {
  return commit ? `Built from commit ${commit}` : null;
}

function NoticesInFull({ notices }: { notices: readonly Notice[] }) {
  return notices.map(({ name, text }) => (
    <article key={name} aria-label={name}>
      <h4>{name}</h4>
      <pre>{text}</pre>
    </article>
  ));
}

export interface AboutWindowProps {
  notices: readonly Notice[];
  onClose(): void;
}

export function AboutWindow({ notices, onClose }: AboutWindowProps) {
  const titleId = useId();
  const licencesId = useId();
  const dialog = useRef<HTMLElement>(null);
  useFocusOnOpening(dialog);
  const commit = builtFrom(import.meta.env.VITE_SAW_COMMIT);

  return (
    <div className="dialog-backdrop">
      <section ref={dialog} role="dialog" aria-modal="true" aria-labelledby={titleId} className="dialog about-saw" tabIndex={-1}>
        <h2 id={titleId}>{ABOUT_TITLE}</h2>
        <p className="muted">Version {tauriConfig.version}</p>
        {commit && <p className="muted">{commit}</p>}
        <section aria-labelledby={licencesId} className="about-licences">
          <h3 id={licencesId}>Licences</h3>
          <NoticesInFull notices={notices} />
        </section>
        <div className="dialog-actions">
          <button type="button" className="primary" onClick={onClose}>
            Done
          </button>
        </div>
      </section>
    </div>
  );
}
