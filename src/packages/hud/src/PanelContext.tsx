import {
  createContext,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react";
import type { EndsLink } from "./ends/ends-link";
export type { EndsLink, EndsOp } from "./ends/ends-link";
import type {
  PlanValueQuery,
  QuotaHistoryQuery,
  Session,
  SourcePreferences,
  SessionsQuery,
  SessionsResponse,
  StatisticsQuery,
  StatisticsResponse,
} from "@agent-hud/protocol";
import type {
  HeldAction,
  HeldView,
  InspectSendResult,
  InspectTarget,
  InspectTargets,
  InspectView,
} from "@agent-hud/protocol";
/** The host's side of the clipboard window: each change answers the new
 * state, which every screen's HUD also hears through `subscribe`. */
export interface InspectServices {
  state(): Promise<InspectView>;
  subscribe(listener: (view: InspectView) => void): () => void;
  /** Reads the latest copy's content: the person points at it. */
  look(): Promise<InspectView>;
  add(): Promise<InspectView>;
  /** A comment on item `id`, or with none the note for the whole message. */
  edit(id: string | null, text: string): Promise<InspectView>;
  remove(id: string): Promise<InspectView>;
  clear(): Promise<InspectView>;
  targets(): Promise<InspectTargets>;
  /** Opens picture `id` in the markup window, to draw on and pin comments. */
  markPicture(id: string): Promise<unknown>;
  send(target: InspectTarget): Promise<InspectSendResult>;
}
/** The host's side of the bubble of messages that wait for the person:
 * every screen's HUD hears each change through `subscribe`. */
export interface HeldServices {
  state(): Promise<HeldView>;
  subscribe(listener: (view: HeldView) => void): () => void;
  /** Answers what waits after it; rejects with why it could not be done. */
  act(id: string, action: HeldAction): Promise<HeldView>;
}
/** What a panel section asks Core. */
export type PanelQueryMethod =
  "statistics" | "sessions" | "quota_history" | "plan_value";
import {
  canReplaceLatest,
  noAnswer,
  observeMethodRevision,
  rememberCachedQuery,
  settled,
  shownAnswer,
  type MethodEpochState,
  type PanelAnswer,
  type ReaderRevisionStamp,
} from "./panel-answers";
/** A button the product adds to the panel's footer, beside Settings: a way
 * out of the HUD to something of its own. `title` is an English catalog key. */
export interface FooterAction {
  id: string;
  title: string;
  icon: ReactNode;
  run(): Promise<unknown>;
}
/** Where the system's glass goes behind the open panel: a rectangle in the
 * HUD page's points, with its corners' radius. */
export interface GlassShape {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}
/** How a glass moves with its piece's tween rather than waiting for it to
 * end: grown from `from` to its shape, or, hidden, faded out, over
 * `seconds` on the cubic Bézier `ease`, in the system's own animation. */
export interface GlassMotion {
  from: GlassShape | null;
  seconds: number;
  ease: [number, number, number, number];
}

export interface PanelServices {
  /** The product's own footer buttons. */
  footerActions?: FooterAction[];
  query(
    method: PanelQueryMethod,
    params: Record<string, unknown>,
  ): Promise<unknown>;
  /** Reads a local image path (or data URI) as a safe data URL for custom
   * HUD backgrounds and image controls. */
  readImage?(src: string): Promise<string>;
  selectSession?(session: Session): void;
  selectProvider?(provider: string): void;
  /** Resolves false when the session could not be reached (the reply card then offers a retry). */
  openSession?(session: Pick<Session, "id">): void | Promise<boolean | void>;
  /** Reads every agent again now, as Settings' "Read all agents again" does
   * (the panel footer's refresh button). */
  refresh?(): Promise<unknown>;
  /** Settings, on the page with this id, such as "agents" (an agent's own: "agents/claude"). */
  openSettingsPage?(page: string): void;
  /** Agent HUD's own sign-in window on `host`, for `provider`'s quota. */
  webSignIn?(provider: string, host: string): void;
  /** The client's own app, brought forward or started, for a step only the
   * user can take there (allowing Agent HUD's hooks in Codex). */
  openClient?(source: string): void;
  sources?: Record<string, SourcePreferences>;
  /** The other screens' HUDs, for one set of dock ends on all of them. */
  ends?: EndsLink;
  /** The clipboard bubble's window, kept by the host for every screen. */
  inspect?: InspectServices;
  /** The messages between agents that wait for the person. */
  held?: HeldServices;
  /** Lays the system's glass named `name` (the panel, the dock, one of its
   * ends) behind that piece, clear or frosted, shown or (`visible` false)
   * waiting hidden, or takes it away (null); with `motion`, grown or faded
   * with the piece's tween. Resolves whether it is there. Absent where the
   * system has no glass. */
  glass?(
    name: string,
    shape: GlassShape | null,
    dark: boolean,
    clear: boolean,
    visible?: boolean,
    motion?: GlassMotion,
  ): Promise<boolean>;
  draft?: {
    unsaved: boolean;
    /** What waits: this display's own layout or the shared one, a HUD style, the app's settings. */
    layout?: "screen" | "shared" | null;
    style?: boolean;
    app?: boolean;
    heldUntil: number | null;
    save(): Promise<unknown>;
    discard(): Promise<unknown>;
    release(): void;
  };
}
const Context = createContext<PanelServices | null>(null);
export function PanelServicesProvider({
  value,
  children,
}: {
  value: PanelServices;
  children: ReactNode;
}) {
  return <Context.Provider value={value}>{children}</Context.Provider>;
}
export const usePanelServices = () => useContext(Context);
interface CachedQuery {
  promise: Promise<unknown>;
  epoch: number;
  seq: number;
}
/** Shared by the measuring and visible panel: one query per committed epoch/revision/key. */
const cache = new Map<string, CachedQuery>();
/** The last answer to each question (its parameters without the time
 * window), whatever revision it came from and whichever panel asked it: a
 * panel that opens shows it at once, a refresh changes it instead of
 * blanking it, and every section follows it as it changes. The measuring
 * copy asks after the visible panel, at a newer revision when Core moved
 * on, so it measures the rows the visible panel shows rather than
 * "Loading" under them (Open #116). */
const latest = new Map<
  string,
  {
    value: unknown;
    epoch: number;
    seq: number;
  }
>();
const methodEpochs = new Map<PanelQueryMethod, MethodEpochState>();
let nextSeq = 0;
const listeners = new Set<() => void>();
const listen = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};
function epochState(method: PanelQueryMethod): MethodEpochState {
  let state = methodEpochs.get(method);
  if (!state) {
    state = { epoch: 0, maxRevision: undefined, mounted: 0, wasEmpty: true };
    methodEpochs.set(method, state);
  }
  return state;
}
/** A section's query: its answer, or until that comes the last answer to the
 * same question (`shownAnswer`). An answer that comes after a newer query was
 * asked still counts while none newer has come (`settled`): while Core indexes,
 * its revision moves every 2 s and answers can take longer than that. */
export function usePanelQuery<T>(
  method: PanelQueryMethod,
  params: StatisticsQuery | SessionsQuery | QuotaHistoryQuery | PlanValueQuery,
  revision: number | string | undefined,
  enabled: boolean,
) {
  const services = usePanelServices();
  const previousStamp = useRef<ReaderRevisionStamp | undefined>(undefined);
  const currentEpoch = methodEpochs.get(method)?.epoch ?? 0;
  const rawKey = JSON.stringify([method, revision, params]);
  const base = JSON.stringify([
    method,
    { ...params, from: undefined, to: undefined },
  ]);
  const [epoch, setEpoch] = useState(currentEpoch);
  const key = `${epoch}:${rawKey}`;
  const [answer, setAnswer] = useState<PanelAnswer<T>>(noAnswer);
  const last = useSyncExternalStore(
    listen,
    () => latest.get(base)?.value as T | undefined,
  );
  const asked = useRef(0);
  const attached = useRef<CachedQuery | null>(null);
  useEffect(() => {
    const state = epochState(method);
    state.mounted += 1;
    return () => {
      const active = methodEpochs.get(method);
      if (active) {
        active.mounted = Math.max(0, active.mounted - 1);
        if (active.mounted === 0) active.wasEmpty = true;
      }
    };
  }, [method]);
  useEffect(() => {
    if (!enabled || !services) {
      attached.current = null;
      return;
    }
    const current = epochState(method);
    const observed = observeMethodRevision(
      current,
      revision,
      previousStamp.current,
    );
    methodEpochs.set(method, observed.state);
    previousStamp.current = observed.stamp;
    const activeEpoch = observed.activeEpoch;
    if (activeEpoch !== epoch) {
      setEpoch(activeEpoch);
    }
    const activeKey = `${activeEpoch}:${rawKey}`;
    let entry = cache.get(activeKey);
    if (!entry) {
      const seq = ++nextSeq;
      const promise = services.query(
        method,
        params as unknown as Record<string, unknown>,
      );
      const created: CachedQuery = { promise, epoch: activeEpoch, seq };
      entry = created;
      rememberCachedQuery(cache, activeKey, created);
    }
    if (attached.current === entry) return;
    attached.current = entry;
    const order = ++asked.current;
    const { promise, epoch: entryEpoch, seq } = entry;
    promise.then(
      (value) => {
        if (canReplaceLatest(latest.get(base), { epoch: entryEpoch, seq })) {
          latest.delete(base);
          latest.set(base, { value, epoch: entryEpoch, seq });
          while (latest.size > 32) latest.delete(latest.keys().next().value!);
          listeners.forEach((listener) => listener());
        }
        setAnswer((currentAnswer) =>
          settled(currentAnswer, {
            key: activeKey,
            base,
            order,
            data: value as T,
            error: null,
          }),
        );
      },
      (error) =>
        setAnswer((currentAnswer) =>
          settled(currentAnswer, {
            key: activeKey,
            base,
            order,
            data: null,
            error: String(error),
          }),
        ),
    );
  }, [rawKey, base, revision, enabled, services, epoch]);
  return {
    ...shownAnswer(answer, key, base, last),
    available: Boolean(services),
  };
}
export type PanelStatistics = StatisticsResponse;
export type PanelSessions = SessionsResponse;
