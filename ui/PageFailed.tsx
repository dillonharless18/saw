import { Component, type ReactNode } from "react";

import { messageOf } from "./errors";

function PageFailed({ error, onReload }: { error: unknown; onReload(): void }) {
  return (
    <div className="dialog-backdrop">
      <div role="alertdialog" aria-modal="true" aria-label="SAW's window stopped" className="dialog">
        <strong>SAW's window stopped</strong>
        <p className="muted small">Something went wrong while drawing it.</p>
        <p className="chat-entry from-notice">{messageOf(error)}</p>
        <p className="muted small">
          Reload to carry on. The music stays open in SAW, but the conversation since it was last saved may be lost.
        </p>
        <div className="dialog-actions">
          <button type="button" className="primary" autoFocus onClick={onReload}>
            Reload
          </button>
        </div>
      </div>
    </div>
  );
}

interface Caught {
  caught: { error: unknown } | null;
}

export class CatchPageFailure extends Component<{ onReload(): void; children: ReactNode }, Caught> {
  state: Caught = { caught: null };

  static getDerivedStateFromError(error: unknown): Caught {
    return { caught: { error } };
  }

  render() {
    const { caught } = this.state;
    if (caught === null) return this.props.children;
    return <PageFailed error={caught.error} onReload={this.props.onReload} />;
  }
}
