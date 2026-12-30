import { useEffect, useId, useRef, useState } from "react";

import type { Bridge, KeptVersion } from "../bridge";
import { useDrawnOverTheWindow } from "../drawnOverTheWindow";
import { messageOf } from "../errors";
import { closingOnEscape } from "../keyPress";
import { useFocusOnOpening } from "../useFocusOnOpening";
import { deleteAsked, KEPT_VERSIONS, nothingKeptWords, versionShown } from "./keptVersions";

export interface KeptVersionsPanelProps {
  bridge: Bridge;
  saved: boolean;
  onOpen(id: string): void;
  onClose(): void;
}

type Doing = { readonly kind: "listing" } | { readonly kind: "renaming"; readonly id: string } | { readonly kind: "deleting"; readonly id: string; readonly title: string };

const LISTING: Doing = { kind: "listing" };

export function KeptVersionsPanel({ bridge, saved, onOpen, onClose }: KeptVersionsPanelProps) {
  const { close, drawOverTheWindow } = useDrawnOverTheWindow(onClose);
  const titleId = useId();
  const panel = useRef<HTMLElement>(null);
  useFocusOnOpening(panel);
  const [versions, setVersions] = useState<readonly KeptVersion[] | null>(null);
  const [doing, setDoing] = useState<Doing>(LISTING);
  const [refused, setRefused] = useState<string | null>(null);

  useEffect(() => {
    let shown = true;
    bridge.keptVersions().then(
      (listed) => shown && setVersions(listed),
      (why: unknown) => shown && setRefused(messageOf(why)),
    );
    return () => {
      shown = false;
    };
  }, [bridge]);

  const keysGoBackTo = useRef<string | null>(null);
  useEffect(() => {
    const back = keysGoBackTo.current;
    if (doing.kind !== "listing" || back === null) return;
    keysGoBackTo.current = null;
    const button = panel.current?.querySelector<HTMLElement>(`[data-keys-back="${CSS.escape(back)}"]`);
    (button ?? panel.current)?.focus();
  }, [doing, versions]);
  const backToTheList = () => setDoing(LISTING);
  const changed = async (change: () => Promise<KeptVersion[]>) => {
    try {
      setVersions(await change());
      setRefused(null);
      backToTheList();
    } catch (why: unknown) {
      setRefused(messageOf(why));
    }
  };
  const escape = () => (doing.kind === "listing" ? close() : backToTheList());

  return drawOverTheWindow(
    <div className="dialog-backdrop">
      <section ref={panel} role="dialog" aria-modal="true" aria-labelledby={titleId} className="dialog kept-versions" tabIndex={-1} onKeyDown={closingOnEscape(escape)}>
        <header className="kept-versions-head">
          <h2 id={titleId}>{KEPT_VERSIONS}</h2>
          <button type="button" className="drawn-window-close" aria-label={`Close ${KEPT_VERSIONS}`} title="Close" onClick={() => close()}>
            ×
          </button>
        </header>
        {doing.kind === "deleting" ? (
          <DeleteAsked title={doing.title} onDelete={() => void changed(() => bridge.deleteKeptVersion(doing.id))} onCancel={backToTheList} />
        ) : (
          <VersionList
            versions={versions}
            saved={saved}
            renaming={doing.kind === "renaming" ? doing.id : null}
            onOpen={(id) => {
              close();
              onOpen(id);
            }}
            onRename={(id) => {
              keysGoBackTo.current = `rename ${id}`;
              setRefused(null);
              setDoing({ kind: "renaming", id });
            }}
            onRenamed={(id, name) => changed(() => bridge.renameKeptVersion(id, name))}
            onDelete={(id, title) => {
              keysGoBackTo.current = `delete ${id}`;
              setRefused(null);
              setDoing({ kind: "deleting", id, title });
            }}
            onCancel={backToTheList}
          />
        )}
        {refused !== null && (
          <p role="alert" className="chat-entry from-notice">
            {refused}
          </p>
        )}
      </section>
    </div>,
  );
}

interface VersionListProps {
  versions: readonly KeptVersion[] | null;
  saved: boolean;
  renaming: string | null;
  onOpen(id: string): void;
  onRename(id: string): void;
  onRenamed(id: string, name: string): Promise<void>;
  onDelete(id: string, title: string): void;
  onCancel(): void;
}

function VersionList({ versions, saved, renaming, onOpen, onRename, onRenamed, onDelete, onCancel }: VersionListProps) {
  if (versions === null) return <p className="muted small">Reading the kept versions…</p>;
  if (versions.length === 0) return <p className="muted small">{nothingKeptWords(saved)}</p>;
  return (
    <ul className="kept-versions-list" aria-label={KEPT_VERSIONS}>
      {versions.map((version) => {
        const shown = versionShown(version);
        return (
          <li key={version.id} className="kept-version">
            {renaming === version.id ? (
              <RenameForm was={version.name ?? ""} onRenamed={(name) => onRenamed(version.id, name)} onCancel={onCancel} />
            ) : (
              <>
                <span className="kept-version-words">
                  <strong className={shown.opens ? undefined : "muted"} title={shown.title}>{shown.title}</strong>
                  <span className="muted small">{shown.kept}</span>
                </span>
                <span className="kept-version-actions">
                  <button type="button" disabled={!shown.opens} title={shown.whyNot ?? undefined} aria-label={`Open “${shown.called}”`} onClick={() => onOpen(version.id)}>
                    Open
                  </button>
                  <button type="button" disabled={!shown.opens} title={shown.whyNot ?? undefined} aria-label={`Rename “${shown.called}”`} data-keys-back={`rename ${version.id}`} onClick={() => onRename(version.id)}>
                    Rename
                  </button>
                  <button type="button" className="quiet" aria-label={`Delete “${shown.called}”…`} data-keys-back={`delete ${version.id}`} onClick={() => onDelete(version.id, shown.called)}>
                    Delete…
                  </button>
                </span>
              </>
            )}
          </li>
        );
      })}
    </ul>
  );
}

function RenameForm({ was, onRenamed, onCancel }: { was: string; onRenamed(name: string): Promise<void>; onCancel(): void }) {
  const [name, setName] = useState(was);
  const [renaming, setRenaming] = useState(false);
  return (
    <form
      className="kept-version-rename"
      onKeyDown={closingOnEscape(onCancel)}
      onSubmit={(event) => {
        event.preventDefault();
        if (renaming) return;
        setRenaming(true);
        void onRenamed(name).finally(() => setRenaming(false));
      }}
    >
      <input autoFocus aria-label={`New name for “${was}”`} value={name} onFocus={(event) => event.currentTarget.select()} onChange={(event) => setName(event.target.value)} />
      <button type="submit" className="primary" disabled={renaming || name.trim() === ""}>
        Rename
      </button>
      <button type="button" className="quiet" onClick={onCancel}>
        Cancel
      </button>
    </form>
  );
}

function DeleteAsked({ title, onDelete, onCancel }: { title: string; onDelete(): void; onCancel(): void }) {
  const asked = deleteAsked(title);
  return (
    <form
      role="alertdialog"
      aria-label={asked}
      className="kept-version-delete"
      onKeyDown={closingOnEscape(onCancel)}
      onSubmit={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <strong>{asked}</strong>
      <p className="muted small">It can’t be brought back. The song and its other versions stay as they are.</p>
      <div className="dialog-actions">
        <button type="button" onClick={onDelete}>
          Delete Version
        </button>
        <button type="submit" autoFocus>
          Cancel
        </button>
      </div>
    </form>
  );
}
