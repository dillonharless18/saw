import { useEffect, useId, useRef, useState } from "react";

import tauriConfig from "../../src-tauri/tauri.conf.json";
import { useFocusOnOpening } from "../useFocusOnOpening";
import type { Notice } from "./notices";
import type { ThirdPartyNotice } from "./thirdParty/thirdPartyNotices";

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

export const THIRD_PARTY_TITLE = "Third-party notices";
const NOTICES_FILE = "THIRD-PARTY-NOTICES.md";

const itemOf = ({ registry, name, version }: ThirdPartyNotice) => `${registry} ${name} ${version}`;

function ThirdPartyNotices({ load }: { load(): Promise<readonly ThirdPartyNotice[]> }) {
  const titleId = useId();
  const [notices, setNotices] = useState<readonly ThirdPartyNotice[] | "loading" | "failed">("loading");
  useEffect(() => {
    let open = true;
    load().then(
      (loaded) => open && setNotices(loaded),
      () => open && setNotices("failed"),
    );
    return () => {
      open = false;
    };
  }, [load]);

  return (
    <section aria-labelledby={titleId} className="about-third-party">
      <h4 id={titleId}>{THIRD_PARTY_TITLE}</h4>
      {notices === "loading" || notices === "failed" ? (
        <p className="muted" role="status">
          {notices === "loading" ? "Loading…" : `The third-party notices could not be opened. They are also in ${NOTICES_FILE}, in SAW's Resources folder.`}
        </p>
      ) : (
        <>
          <p className="muted">SAW includes these {notices.length} open-source crates and packages, each under the licence named beside it.</p>
          {notices.map((notice) => (
            <details key={itemOf(notice)} aria-label={`${notice.name} ${notice.version}`}>
              <summary>
                {notice.name} {notice.version} · {notice.licence}
              </summary>
              {notice.source !== null && <p>{notice.source}</p>}
              {notice.note !== null && <p>{notice.note}</p>}
              {notice.texts.map((text, at) => (
                <pre key={at}>{text}</pre>
              ))}
            </details>
          ))}
        </>
      )}
    </section>
  );
}

export interface AboutWindowProps {
  notices: readonly Notice[];
  thirdPartyNotices(): Promise<readonly ThirdPartyNotice[]>;
  onClose(): void;
}

export function AboutWindow({ notices, thirdPartyNotices, onClose }: AboutWindowProps) {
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
          <ThirdPartyNotices load={thirdPartyNotices} />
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
