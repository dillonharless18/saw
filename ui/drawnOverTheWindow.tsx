import { useEffect, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { useSteady } from "./useSteady";

export type ReportUp = (up: boolean) => void;

export function useReportedUp<Closing extends unknown[]>(report: ReportUp, onClose: (...closing: Closing) => void): (...closing: Closing) => void {
  const reportUp = useSteady(report);
  useEffect(() => {
    reportUp(true);
    return () => reportUp(false);
  }, [reportUp]);
  return (...closing) => {
    reportUp(false);
    onClose(...closing);
  };
}

export const DrawnOverTheWindow = ({ children }: { children: ReactNode }) => createPortal(children, document.body);
