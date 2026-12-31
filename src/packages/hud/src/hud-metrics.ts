/** The HUD's fixed measures: its motion, the notch and card shapes, and the
 * sizes of the dock, its cards and its alerts. */
export const HUD_METRICS = {
  duration: 0.4,
  /** The panel opening and closing, which the pointer waits for. */
  openDuration: 0.2,
  ease: [0.2, 0.8, 0.2, 1] as [number, number, number, number],
  entryDistance: 5,
  collapsedFlare: 8,
  expandedFlare: 16,
  notchRadius: 12,
  fallbackRadius: 10,
  panelRadius: 26,
  agentPanelMinimum: 440,
  agentPanelInset: 100,
  defaultPanelHeight: 326,
  cardGap: 6,
  cardRadius: 22,
  bubbleWidth: 196,
  bubbleRadius: 14,
  dockHeight: 26,
  dockTextSize: 9,
  edgeMargin: 3,
  alertWidth: 470,
  alertWing: 112,
  alertPadding: 16,
} as const;
