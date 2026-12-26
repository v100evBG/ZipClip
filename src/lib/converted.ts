import { invoke } from "@tauri-apps/api/core";

/**
 * Plays a video the built-in player can't open: FFmpeg converts it to H.264 while you watch, and the
 * result is fed to the player piece by piece. Seeking outside the ready part restarts the conversion there.
 */
export class ConvertedSource {
  private media = new MediaSource();
  private buffer: SourceBuffer | null = null;
  private url = URL.createObjectURL(this.media);
  private run = 0;
  private session = 0;
  private timer = 0;

  constructor(private video: HTMLVideoElement, private id: number, private duration: number, start: number, private onError: () => void) {
    video.src = this.url;
    video.addEventListener("seeking", this.seeking);
    this.media.addEventListener("sourceopen", () => {
      this.media.duration = duration;
      if (start) video.currentTime = start;
      this.restart(start);
    }, { once: true });
  }

  private covers(time: number) {
    const b = this.video.buffered;
    for (let i = 0; i < b.length; i++) if (time >= b.start(i) - 0.2 && time < b.end(i)) return true;
    return false;
  }

  private seeking = () => {
    clearTimeout(this.timer);
    if (this.covers(this.video.currentTime)) return;
    // Wait for a drag along the timeline to settle before restarting.
    this.timer = window.setTimeout(() => this.restart(this.video.currentTime), 160);
  };

  private idle() {
    const b = this.buffer!;
    return b.updating ? new Promise<void>((r) => b.addEventListener("updateend", () => r(), { once: true })) : Promise.resolve();
  }

  private async restart(at: number) {
    const run = ++this.run;
    at = Math.min(at, Math.max(0, this.duration - 0.5));
    try {
      const s = await invoke<{ session: number; has_audio: boolean }>("preview_start", { id: this.id, at });
      if (run !== this.run) return void invoke("preview_stop", { session: s.session });
      this.session = s.session;
      this.buffer ??= this.media.addSourceBuffer(`video/mp4; codecs="avc1.640033${s.has_audio ? ",mp4a.40.2" : ""}"`);
      if (this.media.readyState === "open") this.buffer.abort();
      await this.idle();
      this.buffer.remove(0, Infinity);
      await this.idle();
      if (run !== this.run) return;
      this.buffer.timestampOffset = at;
      await this.pump(run, s.session);
    } catch (e) {
      if (run === this.run) {
        console.error("preview conversion", e);
        this.onError();
      }
    }
  }

  private async pump(run: number, session: number) {
    let received = 0;
    while (run === this.run) {
      const b = this.buffer!, now = this.video.currentTime;
      const ahead = b.buffered.length ? b.buffered.end(b.buffered.length - 1) - now : 0;
      if (ahead > 15) {
        await new Promise((r) => setTimeout(r, 400));
        continue;
      }
      const chunk = await invoke<ArrayBuffer>("preview_read", { session });
      if (run !== this.run) return;
      if (!chunk.byteLength) {
        if (!received) throw new Error("nothing converted");
        if (this.media.readyState === "open") this.media.endOfStream();
        return;
      }
      received += chunk.byteLength;
      b.appendBuffer(chunk);
      await this.idle();
      if (run === this.run && b.buffered.length && now - b.buffered.start(0) > 40) {
        b.remove(0, now - 20);
        await this.idle();
      }
    }
  }

  close() {
    this.run++;
    clearTimeout(this.timer);
    this.video.removeEventListener("seeking", this.seeking);
    if (this.session) invoke("preview_stop", { session: this.session });
    this.video.removeAttribute("src");
    this.video.load();
    URL.revokeObjectURL(this.url);
  }
}
