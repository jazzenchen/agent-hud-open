import { useEffect, useState } from "react";

const QUERY = "(prefers-reduced-transparency: reduce)";

/** Whether the system is set to Reduce Transparency, as the web view reports
 * it; false where it does not. */
export function useReducesTransparency(): boolean {
  const [reduces, setReduces] = useState(
    () =>
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia(QUERY).matches,
  );
  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const media = window.matchMedia(QUERY);
    const changed = () => setReduces(media.matches);
    changed();
    media.addEventListener("change", changed);
    return () => media.removeEventListener("change", changed);
  }, []);
  return reduces;
}
