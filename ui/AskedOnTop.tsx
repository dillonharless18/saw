import type { ReactNode } from "react";

export function AskedOnTop({ children }: { children: ReactNode }) {
  return <div className="dialog-backdrop asked-on-top">{children}</div>;
}
