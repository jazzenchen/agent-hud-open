import type { BotSpec } from "./bot-spec";
import type { BotForm } from "./bot-form";
import type { BotMotion } from "./bot-motion";
import { botFace, type BotFace } from "./bot-face";
import { easeInOut } from "./bot-moves";
import { group } from "./scratch";

type Context = CanvasRenderingContext2D;
type Portrait = NonNullable<BotSpec["portrait"]>;

// Both portraits use a 100 unit square. The dock's 38px ring leaves only
// 21px for the entire face, so retain a full pixel for the frame and chain.
function disc(c: Context, x: number, y: number, radius: number) {
  c.beginPath();
  c.arc(x, y, radius, 0, Math.PI * 2);
}

function eye(
  c: Context,
  face: BotFace,
  side: number,
  x: number,
  y: number,
  diamond: boolean,
  small: boolean,
) {
  c.save();
  c.translate(x, y);
  const size = Math.min(1.18, face.wide * (1 + 0.18 * side * face.lean));
  c.scale(size, size);
  c.fillStyle = c.strokeStyle = diamond ? "#fff" : "#101314";
  c.lineWidth = small ? 5.2 : 3.6;
  c.lineCap = "round";
  if (face.crossed > 0.5) {
    c.beginPath();
    c.moveTo(-5, -5);
    c.lineTo(5, 5);
    c.moveTo(-5, 5);
    c.lineTo(5, -5);
    c.stroke();
  } else if (face.happy > 0.5 || face.open < 0.22) {
    c.beginPath();
    c.moveTo(-5.5, 1);
    c.quadraticCurveTo(0, 1 - 10 * face.happy, 5.5, 1);
    c.stroke();
  } else {
    c.scale(1, face.open);
    if (diamond) {
      const r = small ? 9 : 8;
      c.beginPath();
      c.moveTo(0, -r);
      c.lineTo(r, 0);
      c.lineTo(0, r);
      c.lineTo(-r, 0);
      c.closePath();
      c.fill();
    } else {
      const bead = c.createRadialGradient(-3, -3, 0, -1, -1, 8);
      bead.addColorStop(0, "#4e504f");
      bead.addColorStop(0.42, "#181b1c");
      bead.addColorStop(1, "#030607");
      c.fillStyle = bead;
      disc(c, 0, 0, small ? 7.8 : 7);
      c.fill();
      c.fillStyle = "#fff";
      disc(c, -2.6, -2.8, small ? 2.1 : 1.45);
      c.fill();
    }
  }
  c.restore();
}

function monitor(
  c: Context,
  face: BotFace,
  dx: number,
  dy: number,
  small: boolean,
  light: boolean,
) {
  // Keep the recessed screen and the deeper right-hand side of the case.
  // A thin bevel separates the charcoal case from the dark dock.
  c.beginPath();
  c.roundRect(2, 14, 96, 72, 6);
  c.fillStyle = "#323234";
  c.fill();
  c.save();
  c.clip();
  const turn = 4 * dx;
  c.fillStyle = light ? "#525254" : "#646568";
  c.fillRect(2, 14, 81 + turn, 72);
  c.fillStyle = "#303032";
  c.fillRect(9 + turn, 26, 64, 48);
  c.fillRect(74 + turn, 74, 10, 12);
  c.restore();
  c.lineWidth = small ? 4.5 : 3.5;
  c.strokeStyle = light ? "#19191a" : "#a3a4a6";
  c.stroke();
  for (const side of [-1, 1])
    eye(
      c,
      face,
      side,
      41 + side * 13 + turn + 8 * dx,
      50 + 12 * dy,
      true,
      small,
    );
}

// The scalloped orange silhouette with a single lens: the opt-in `monocle`
// style. Its glass and cord remain upright as the eyes turn.
let scallops: Path2D | undefined;
function monocle(
  c: Context,
  face: BotFace,
  dx: number,
  dy: number,
  small: boolean,
) {
  scallops ??= new Path2D(
    "M38 5 C44 -2 56 -2 62 5 Q77 1 83 17 Q97 22 95 38 " +
      "Q105 50 95 62 Q97 78 83 83 Q77 98 62 95 Q50 105 38 95 " +
      "Q23 98 17 83 Q3 78 5 62 Q-5 50 5 38 Q3 22 17 17 Q23 1 38 5Z",
  );
  const orange = c.createRadialGradient(26, 8, 2, 39, 30, 73);
  orange.addColorStop(0, "#f47c54");
  orange.addColorStop(0.52, "#e9623c");
  orange.addColorStop(0.93, "#d24825");
  orange.addColorStop(1, "#e45a32");
  c.fillStyle = orange;
  c.fill(scallops);

  const x = 64 + 9 * dx;
  const y = 34 + 10 * dy;
  const r = small ? 13.7 : 11;
  c.strokeStyle = "#181b1d";
  c.lineCap = "round";
  c.lineWidth = small ? 5 : 3;
  c.beginPath();
  c.moveTo(x + r * 0.8, y + r * 0.55);
  c.quadraticCurveTo(x + r + 2, y + 23, 88 + dx * 3, 55 + dy * 6);
  c.stroke();
  disc(c, x, y, r);
  c.fillStyle = small ? "#ff9262" : "#cf4826";
  c.fill();
  c.stroke();
  for (const side of [-1, 1]) {
    eye(
      c,
      face,
      side,
      x + 1.8 * dx - (side < 0 ? (small ? 27 : 24) : 0),
      y + 1.8 * dy,
      false,
      small,
    );
  }
}

export function drawPortrait(
  c: Context,
  kind: Portrait,
  form: BotForm,
  motion: BotMotion,
) {
  const amount = easeInOut(motion.morph);
  if (amount < 1) {
    c.globalAlpha = 1 - amount;
    c.drawImage(form.artwork, 0, 0, 1, 1);
    c.globalAlpha = 1;
  }
  if (amount === 0) return;

  function paint(ctx: Context, face: BotFace) {
    // AgentMark normalises by distance + 120. Give the gaze a useful range
    // inside the ring without letting distant pointers push eyes off the face.
    const reach = Math.hypot(0.115, face.look, face.lookY);
    const x = face.look / reach,
      y = face.lookY / reach;
    const small = ctx.getTransform().a < 40;
    ctx.save();
    ctx.scale(0.01, 0.01);
    if (kind === "trae") monitor(ctx, face, x, y, small, form.light);
    else monocle(ctx, face, x, y, small);
    ctx.restore();
  }
  function draw(ctx: Context) {
    paint(ctx, motion.face);
    if (motion.helper) {
      ctx.save();
      ctx.translate(0.73, 0.53);
      ctx.scale(0.4, 0.4);
      paint(ctx, botFace());
      ctx.restore();
    }
  }
  if (amount === 1) draw(c);
  else group(c, amount, draw, "lighter");
}
