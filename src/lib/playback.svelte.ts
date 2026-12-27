/** Playback choices that carry over from one video to the next. */
class Playback {
  volume = $state(1);
  /** Back to normal when the app starts again, so nobody wonders why everything is slow. */
  rate = $state(1);
  muted = $state(false);
  /** Keep or delete starts silent until the sound is turned on there, and remembers that. */
  reviewMuted = $state(localStorage.reviewSound !== "1");
}
export const playback = new Playback();
const saved = Number(localStorage.volume ?? 1);
if (saved >= 0 && saved <= 1) playback.volume = saved;

export function setMuted(review: boolean, to: boolean) {
  if (!review) playback.muted = to;
  else {
    playback.reviewMuted = to;
    localStorage.reviewSound = to ? "0" : "1";
  }
}

export const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 4];

export function setVolume(to: number) {
  playback.volume = Math.min(1, Math.max(0, Math.round(to * 100) / 100));
  localStorage.volume = playback.volume;
}

/** Full screen, where buttons and the mouse pointer hide when nothing happens for a moment. */
class Stage {
  full = $state(false);
  idle = $state(false);
}
export const stage = new Stage();

let timer = 0;
function rest(idle: boolean) {
  stage.idle = idle;
  document.documentElement.toggleAttribute("data-idle", idle);
}
/** Shows the buttons again. */
export function wake() {
  clearTimeout(timer);
  if (stage.idle) rest(false);
  if (stage.full) timer = window.setTimeout(() => (document.querySelector("[data-stay]:hover, [data-stay] :focus-visible") ? wake() : rest(true)), 2500);
}
document.addEventListener("fullscreenchange", () => {
  stage.full = !!document.fullscreenElement;
  wake();
});
// The browser also reports movement when the page changes under a still mouse.
let x = -1, y = -1;
document.addEventListener("pointermove", (e) => {
  if (!stage.full || (e.screenX === x && e.screenY === y)) return;
  x = e.screenX;
  y = e.screenY;
  wake();
});
document.addEventListener("pointerdown", () => { if (stage.full) wake(); });

/** An element around the player marked data-fullscreen fills the screen instead, so it stays full when the file changes. */
export function toggleFull(box: HTMLElement) {
  if (document.fullscreenElement) document.exitFullscreen();
  else (box.closest("[data-fullscreen]") ?? box).requestFullscreen().catch(() => {});
}
