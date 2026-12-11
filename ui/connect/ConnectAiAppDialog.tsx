import { useEffect, useId, useState } from "react";

import type { AiAppView, AiAppsView, Bridge } from "../bridge";
import { messageOf } from "../errors";
import { claudeCodeLine, configSnippet } from "./connectLines";

export const CONNECT_TITLE = "Connect an AI App";
export const SWITCH_LABEL = "Let AI Apps Connect";

type ConnectBridge = Pick<
  Bridge,
  "aiApps" | "setLettingAiAppsConnect" | "takeBackAiApp" | "installInClaudeDesktop" | "onAiAppsChanged" | "copyText"
>;

export interface ConnectAiAppDialogProps {
  bridge: ConnectBridge;
  onClose(): void;
}

type Installing = { type: "not yet" } | { type: "asked" } | { type: "failed"; why: string };

export function ConnectAiAppDialog({ bridge, onClose }: ConnectAiAppDialogProps) {
  const titleId = useId();
  const [view, setView] = useState<AiAppsView | null>(null);
  const [installing, setInstalling] = useState<Installing>({ type: "not yet" });
  const [failed, setFailed] = useState<string | null>(null);
  const answered = (asked: Promise<AiAppsView>) =>
    asked.then(
      (changed) => {
        setFailed(null);
        setView(changed);
      },
      (why: unknown) => setFailed(messageOf(why)),
    );

  useEffect(() => {
    let heard = false;
    const stop = bridge.onAiAppsChanged((changed) => {
      heard = true;
      setView(changed);
    });
    bridge.aiApps().then(
      (read) => heard || setView(read),
      (why: unknown) => setFailed(messageOf(why)),
    );
    return stop;
  }, [bridge]);

  const install = () =>
    bridge.installInClaudeDesktop().then(
      () => setInstalling({ type: "asked" }),
      (why: unknown) => setInstalling({ type: "failed", why: messageOf(why) }),
    );

  return (
    <div className="dialog-backdrop">
      <section role="dialog" aria-modal="true" aria-labelledby={titleId} className="dialog connect-dialog">
        <h2 id={titleId}>{CONNECT_TITLE}</h2>
        <p>
          Let an AI app you already use compose in the project open in SAW. Its note changes come to you here as proposals to
          accept.
        </p>
        {failed !== null && <p role="alert">{failed}</p>}
        {view && (
          <>
            <TheSwitch view={view} onSwitch={(on) => answered(bridge.setLettingAiAppsConnect(on))} />
            <AppsAllowed apps={view.apps} onTakeBack={(name) => answered(bridge.takeBackAiApp(name))} />
            {"missing" in view.helper ? (
              <p role="alert">{view.helper.missing}</p>
            ) : (
              <WaysToConnect helper={view.helper.path} installing={installing} onInstall={install} copy={bridge.copyText} />
            )}
          </>
        )}
        <div className="dialog-actions">
          <button type="button" className="primary" onClick={onClose} autoFocus>
            Done
          </button>
        </div>
      </section>
    </div>
  );
}

function TheSwitch({ view, onSwitch }: { view: AiAppsView; onSwitch(on: boolean): void }) {
  return (
    <>
      <label className="dialog-check">
        <input type="checkbox" checked={view.on} onChange={(event) => onSwitch(event.target.checked)} />
        {SWITCH_LABEL}
      </label>
      {view.notice !== null && <p role="alert">AI apps can&apos;t connect: {view.notice}</p>}
    </>
  );
}

function AppsAllowed({ apps, onTakeBack }: { apps: AiAppView[]; onTakeBack(name: string): void }) {
  return (
    <section aria-label="Apps allowed">
      <h3>Apps allowed</h3>
      {apps.length === 0 ? (
        <p className="connect-hint">No apps yet. SAW asks you the first time an app wants in.</p>
      ) : (
        <ul className="connect-apps">
          {apps.map(({ name, connected }) => (
            <li key={name}>
              <span>{connected ? `${name} (connected now)` : name}</span>
              <button type="button" className="quiet" aria-label={`Take Back ${name}`} onClick={() => onTakeBack(name)}>
                Take Back
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

interface WaysProps {
  helper: string;
  installing: Installing;
  onInstall(): void;
  copy(text: string): Promise<void>;
}

function WaysToConnect({ helper, installing, onInstall, copy }: WaysProps) {
  return (
    <>
      <section aria-label="Claude Desktop">
        <h3>Claude Desktop</h3>
        <p className="connect-hint">
          Installs SAW as an extension that runs <code>{helper}</code>.
        </p>
        <div className="dialog-actions">
          <button type="button" onClick={onInstall}>
            Install in Claude Desktop
          </button>
        </div>
        {installing.type === "asked" && <p role="status">Claude Desktop is asking to install SAW: click Install there.</p>}
        {installing.type === "failed" && <p role="alert">{installing.why}</p>}
      </section>
      <Copyable title="Claude Code" text={claudeCodeLine(helper)} hint="Run it in a terminal." copy={copy} />
      <Copyable title="Cursor and other apps" text={configSnippet(helper)} hint="Add it to the app's MCP settings." copy={copy} />
    </>
  );
}

type Copying = "not yet" | "copied" | "failed";

function Copyable({ title, text, hint, copy }: { title: string; text: string; hint: string; copy(text: string): Promise<void> }) {
  const [copying, setCopying] = useState<Copying>("not yet");
  return (
    <section aria-label={title}>
      <h3>{title}</h3>
      <pre className="connect-code">
        <code>{text}</code>
      </pre>
      <div className="dialog-actions">
        <button
          type="button"
          aria-label={`Copy for ${title}`}
          onClick={() =>
            copy(text).then(
              () => setCopying("copied"),
              () => setCopying("failed"),
            )
          }
        >
          {copying === "copied" ? "Copied" : "Copy"}
        </button>
        <span className="connect-hint">{copying === "failed" ? "SAW couldn't copy it. Select the text and copy it instead." : hint}</span>
      </div>
    </section>
  );
}
