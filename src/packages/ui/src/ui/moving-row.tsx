import {
  useEffect,
  useState,
  useSyncExternalStore,
  type CSSProperties,
  type ReactNode,
} from "react";
import { Leaving, TIMES, type Motion } from "../lib/leaving";

const still = () =>
  window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** The rows of one list that are leaving it or about to come
 * (`lib/leaving`), drawn again with each step. */
export function useLeaving<T>(keyOf: (item: T) => string): Leaving<T> {
  const [leaving] = useState(() => new Leaving(keyOf, still));
  useSyncExternalStore(leaving.subscribe, leaving.version);
  return leaving;
}

/** The lengths of the steps, for global.css to draw them by. */
const times = (late = 0) =>
  ({
    "--draw": `${TIMES.draw}ms`,
    "--wipe": `${TIMES.wipe}ms`,
    "--close": `${TIMES.close}ms`,
    "--late": `${late}ms`,
  }) as CSSProperties;

/** A row of a list as it stands: wiped and closed as it leaves, or written
 * as it comes back (`comes`, asked once, as the row appears). */
export function MovingRow({
  motion,
  comes = false,
  onCame,
  children,
}: {
  motion?: Motion;
  comes?: boolean;
  /** It was written, so it is not again. */
  onCame?: () => void;
  children: ReactNode;
}) {
  const [written] = useState(comes);
  useEffect(() => {
    if (written) onCame?.();
  }, []);
  return (
    <div
      className="moving"
      data-motion={motion?.phase}
      data-appears={written && !motion ? "written" : undefined}
      style={times(motion?.late)}
    >
      <div>{children}</div>
    </div>
  );
}

/** A title, with the line through it that says the session is being
 * archived. It is as wide as its words; `lines` lets it run over several. */
export function Struck({
  motion,
  ink,
  lines = false,
  children,
}: {
  motion?: Motion;
  /** The colour it takes while it is struck. */
  ink: string;
  lines?: boolean;
  children: ReactNode;
}) {
  return (
    <span
      data-struck={motion?.struck ? motion.phase : undefined}
      style={
        {
          ...times(motion?.late),
          "--struck-ink": ink,
          ...(!lines && {
            display: "block",
            width: "fit-content",
            maxWidth: "100%",
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }),
        } as CSSProperties
      }
    >
      {children}
    </span>
  );
}
