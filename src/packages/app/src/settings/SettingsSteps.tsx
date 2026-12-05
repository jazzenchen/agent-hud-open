/* Settings building blocks for what a page says and keeps aside: the steps
 * under a problem, a line to copy, and the fold that keeps a page's details
 * out of the way. */
import { useState, type ReactNode } from "react";
import { ChevronRight } from "lucide-react";

/** What to do about a problem, under the row that names it: a line of
 * words, a command to copy, the places looked at, and its buttons. */
export function Steps({
  children,
  actions,
}: {
  children?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <div className="settings-steps">
      {children}
      {actions && <div className="settings-steps-actions">{actions}</div>}
    </div>
  );
}

/** A line to copy and run, with its button. */
export function CodeLine({
  children,
  action,
}: {
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="settings-code">
      <code>{children}</code>
      {action}
    </div>
  );
}

/** What a page keeps out of the way: one folded row that opens the sections
 * under it. Unlike a `Collapsible`, what it opens are sections of the page
 * itself, each with its own heading and card. `summary` says what is worth
 * opening it for (a count of things that do not work). */
export function Details({
  title,
  summary,
  children,
}: {
  title: ReactNode;
  summary?: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <div
        className={`settings-card settings-collapsible${open ? " is-open" : ""}`}
      >
        <button
          type="button"
          className="settings-collapsible-header"
          aria-expanded={open}
          onClick={() => setOpen((value) => !value)}
        >
          <ChevronRight className="settings-chevron" size={14} />
          <span className="settings-row-text">
            <span className="settings-row-title">
              <span>{title}</span>
            </span>
          </span>
          {summary && (
            <span className="settings-collapsible-summary">{summary}</span>
          )}
        </button>
      </div>
      {open && children}
    </>
  );
}
