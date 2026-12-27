import type { Drawn, Item } from "./types";

export type Kind = "text" | "arrow" | "box" | "blur";
/** Something drawn on a video. Places and sizes are parts of the picture, from 0 to 1, so they fit every resolution. */
export interface Mark {
  id: number; kind: Kind;
  /** For an arrow, `w` and `h` lead from its tail to its tip and can be negative. For text they follow from the words. */
  x: number; y: number; w: number; h: number;
  /** When it shows, in seconds of the video. */
  start: number; end: number;
  color: string;
  /** Height of the letters or thickness of the line, as a part of the picture's height. */
  size: number;
  text: string;
}
/** The same number as in export.rs. */
export const BLUR = 0.025;
export const COLORS = ["#ffffff", "#ffd60a", "#ff453a", "#30d158", "#0a84ff", "#000000"];

export function parse(json: string): Mark[] {
  try {
    const list = JSON.parse(json || "[]");
    return Array.isArray(list) ? list : [];
  } catch {
    return [];
  }
}

const font = (m: Mark, H: number) => `600 ${m.size * H}px "Segoe UI", sans-serif`;
const lines = (m: Mark) => (m.text || " ").split("\n");
const LINE = 1.25;
const ruler = document.createElement("canvas").getContext("2d")!;

/** The size of the drawing itself in a picture of W by H, without its outline. */
export function area(m: Mark, W: number, H: number) {
  if (m.kind !== "text") return { x: Math.min(m.x, m.x + m.w) * W, y: Math.min(m.y, m.y + m.h) * H, w: Math.abs(m.w) * W, h: Math.abs(m.h) * H };
  ruler.font = font(m, H);
  return { x: m.x * W, y: m.y * H, w: Math.max(...lines(m).map((l) => ruler.measureText(l).width)), h: lines(m).length * m.size * H * LINE };
}
const margin = (m: Mark, H: number) => (m.kind === "text" ? 0.12 : m.kind === "arrow" ? 4 : 1) * m.size * H + 2;

function paint(c: CanvasRenderingContext2D, m: Mark, W: number, H: number) {
  c.lineJoin = c.lineCap = "round";
  const edge = m.color === "#000000" ? "rgb(255 255 255 / 0.85)" : "rgb(0 0 0 / 0.75)";
  if (m.kind === "text") {
    c.font = font(m, H);
    c.textBaseline = "middle";
    c.lineWidth = m.size * H * 0.16;
    lines(m).forEach((line, i) => {
      const y = m.y * H + (i + 0.5) * m.size * H * LINE;
      c.strokeStyle = edge;
      c.strokeText(line, m.x * W, y);
      c.fillStyle = m.color;
      c.fillText(line, m.x * W, y);
    });
    return;
  }
  const thick = m.size * H, x = m.x * W, y = m.y * H, w = m.w * W, h = m.h * H;
  const shape = new Path2D(), head = new Path2D();
  if (m.kind === "box") shape.rect(x, y, w, h);
  else {
    const length = Math.hypot(w, h) || 1, [ux, uy] = [w / length, h / length], tip = Math.min(length, thick * 4.5), wide = tip * 0.6;
    const [bx, by] = [x + w - ux * tip, y + h - uy * tip];
    // The line stops inside the head, so the tip stays sharp.
    shape.moveTo(x, y);
    shape.lineTo(bx + ux * tip * 0.3, by + uy * tip * 0.3);
    head.moveTo(x + w, y + h);
    head.lineTo(bx - uy * wide, by + ux * wide);
    head.lineTo(bx + uy * wide, by - ux * wide);
    head.closePath();
  }
  c.strokeStyle = edge;
  c.lineWidth = thick * 1.5;
  c.stroke(shape);
  c.lineWidth = thick * 0.5;
  c.stroke(head);
  c.strokeStyle = c.fillStyle = m.color;
  c.lineWidth = thick;
  c.stroke(shape);
  c.fill(head);
}

/** Draws a mark on a canvas just big enough for it. The preview and the finished video both come from here. */
export function render(canvas: HTMLCanvasElement, m: Mark, W: number, H: number, inside = false) {
  const a = area(m, W, H), pad = margin(m, H), even = (v: number) => Math.floor(v / 2) * 2;
  let [left, top, right, bottom] = [even(a.x - pad), even(a.y - pad), even(a.x + a.w + pad) + 2, even(a.y + a.h + pad) + 2];
  if (inside) [left, top, right, bottom] = [Math.max(0, left), Math.max(0, top), Math.min(W, right), Math.min(H, bottom)];
  const w = right - left, h = bottom - top;
  if (w < 2 || h < 2) return null;
  const sharp = inside ? 1 : devicePixelRatio;
  canvas.width = Math.ceil(w * sharp);
  canvas.height = Math.ceil(h * sharp);
  const c = canvas.getContext("2d")!;
  c.setTransform(sharp, 0, 0, sharp, -left * sharp, -top * sharp);
  paint(c, m, W, H);
  return { x: left, y: top, w, h };
}

/** Turns drawings into what FFmpeg puts on the video. Without `pictures` it only says where they are, which is enough to plan. */
export function bake(marks: Mark[], item: Item, pictures: boolean): Drawn[] {
  const shrink = Math.min(1, 3840 / item.width), W = Math.round(item.width * shrink), H = Math.round(item.height * shrink);
  return marks.flatMap((m) => {
    const { start, end } = m;
    if (m.kind === "blur" || !pictures) {
      const x = Math.max(0, m.x), y = Math.max(0, m.y);
      return [{ start, end, x, y, w: Math.min(1, m.x + m.w) - x, h: Math.min(1, m.y + m.h) - y, picture: m.kind === "blur" ? null : "" }];
    }
    if (m.kind === "text" && !m.text.trim()) return [];
    const canvas = document.createElement("canvas"), at = render(canvas, m, W, H, true);
    return at ? [{ start, end, x: at.x / W, y: at.y / H, w: at.w / W, h: at.h / H, picture: canvas.toDataURL("image/png").split(",")[1] }] : [];
  });
}
