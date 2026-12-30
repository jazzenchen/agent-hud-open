import { useEffect, useRef } from "react";
import { Search, X } from "lucide-react";
import type { Translate } from "@agent-hud/ui/format";

/** Compact filter field at the top of the Settings sidebar. Focuses on
 * Cmd+K / Ctrl+K, opens the first match on Enter, and clears on Escape. */
export function SidebarSearch({
  value,
  onChange,
  onSubmit,
  mac,
  t,
}: {
  value: string;
  onChange: (next: string) => void;
  onSubmit: () => void;
  mac: boolean;
  t: Translate;
}) {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing) return;
      const mod = mac ? event.metaKey : event.ctrlKey || event.metaKey;
      if (
        mod &&
        !event.altKey &&
        !event.shiftKey &&
        event.key.toLowerCase() === "k"
      ) {
        event.preventDefault();
        inputRef.current?.focus();
        inputRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mac]);

  const shortcut = mac ? "⌘K" : "Ctrl+K";

  return (
    <div className="sidebar-search">
      <Search className="sidebar-search-icon" size={12} aria-hidden="true" />
      <input
        ref={inputRef}
        type="search"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Escape") {
            event.preventDefault();
            onChange("");
            inputRef.current?.blur();
          } else if (event.key === "Enter") {
            event.preventDefault();
            onSubmit();
          }
        }}
        placeholder={t("Filter settings…")}
        aria-label={t("Filter settings…")}
        spellCheck={false}
      />
      {value ? (
        <button
          type="button"
          className="sidebar-search-clear"
          aria-label={t("Clear filter")}
          onClick={() => {
            onChange("");
            inputRef.current?.focus();
          }}
        >
          <X size={12} />
        </button>
      ) : (
        <kbd className="sidebar-search-kbd" aria-hidden="true">
          {shortcut}
        </kbd>
      )}
    </div>
  );
}
