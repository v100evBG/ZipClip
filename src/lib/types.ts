export interface Item {
  id: number; path: string; name: string; ext: string; game: string; kind: "video" | "image";
  size: number; taken: number; date_label: string; time_label: string; duration: number;
  width: number; height: number; fps: number; codec: string; hdr: boolean; audio_tracks: number;
  favorite: boolean;
  /** 0 not reviewed, 1 keep, 2 delete */
  review: number;
  /** 0 waiting, 1 ready, 2 unreadable, 3 being read */
  status: number;
  thumb: string | null;
}
export interface Settings { folder: string | null; lang: "en" | "bg"; theme: "system" | "light" | "dark"; accent: string | null }
export type View = "library" | "review" | "space" | "settings";
