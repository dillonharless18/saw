import { useEffect, useState } from "react";

const WHAT_CHANGES_THE_COLOURS = ["data-theme", "data-colour-theme"];

export function useThemeVersion(): number {
  const [themeVersion, setThemeVersion] = useState(0);
  useEffect(() => {
    const observer = new MutationObserver(() => setThemeVersion((v) => v + 1));
    observer.observe(document.documentElement, { attributes: true, attributeFilter: WHAT_CHANGES_THE_COLOURS });
    return () => observer.disconnect();
  }, []);
  return themeVersion;
}
