/** The story's steps, in milliseconds. */
export const STORY = {
  /** Around the notch, the robots come out first. */
  enter: 320,
  /** An open envelope pops up beside the sender; a letter slides in. */
  pack: 500,
  /** The flap closes and the envelope folds into a paper plane. */
  fold: 600,
  /** In the air, a dashed trail behind it. */
  fly: 1500,
  /** Beside the receiver it unfolds into the envelope and opens. */
  unfold: 600,
  /** The letter slides into the receiver, which bounces; the envelope fades. */
  deliver: 600,
  /** A refused one drops from halfway and bursts open. */
  fall: 700,
  /** One that was not taken turns round beside the receiver, flies to the
   * bubble of messages that wait for the person, and goes into it. */
  turn: 360,
  home: 1300,
  tuck: 320,
  /** Around the notch, the robots go back in. */
  leave: 300,
  /** Reduced motion: an envelope fades in by each side in turn. */
  still: 1800,
} as const;
