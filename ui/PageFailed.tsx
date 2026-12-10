import { Component, type ReactNode } from "react";

import { messageOf } from "./errors";

export interface PageFailedProps {
  error: unknown;
  onReload(): void;
}

export function PageFailed({ error, onReload }: PageFailedProps) {
  return (
    <div className="dialog-backdrop">
      <div role="alertdialog" aria-modal="true" aria-label="SAW's window stopped" className="dialog">
        <strong>SAW's window stopped</strong>
        <p className="muted small">
          Something went wrong while drawing it. Reload to carry on: your project stays open in SAW.
        </p>
        <p className="chat-entry from-notice">{messageOf(error)}</p>
        <div className="dialog-actions">
          <button type="button" className="primary" autoFocus onClick={onReload}>
            Reload
          </button>
        </div>
      </div>
    </div>
  );
}

export interface CatchPageFailureProps {
  reload(): void;
  children: ReactNode;
}

interface Caught {
  failed: boolean;
  error: unknown;
}

const NOTHING_CAUGHT: Caught = { failed: false, error: null };

export class CatchPageFailure extends Component<CatchPageFailureProps, Caught> {
  state = NOTHING_CAUGHT;

  static getDerivedStateFromError(error: unknown): Caught {
    return { failed: true, error };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return <PageFailed error={this.state.error} onReload={this.props.reload} />;
  }
}
