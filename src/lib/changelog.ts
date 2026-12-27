/** What each version added, newest first. Add an entry here with every release. */
export const CHANGELOG: { version: string; en: string[]; bg: string[] }[] = [
  {
    version: "0.4.1",
    en: ["The Expired list in Shared links shows only links that no longer work.", "Setup shows the space FFmpeg and ZipClip take on separate lines."],
    bg: ["Изтекли в Споделени показва само линковете, които вече не работят.", "Инсталаторът показва мястото за FFmpeg и ZipClip на отделни редове."],
  },
  {
    version: "0.4.0",
    en: [
      "Draw text, arrows, boxes and blur on videos.",
      "Colored tags, suggested highlights and SteelSeries Moments folders.",
      "Choose where to upload a link: filebin, tmpfiles.org or uguu.me.",
      "Shared links can be opened in your browser or downloaded.",
      "Use your own filebin server or update source.",
      "Pick a resolution when shrinking recordings, and see the expected Mbps.",
      "Saved clips now have the sound tracks combined, unless you choose otherwise.",
      "Double-click a video in Free up space to open it.",
      "Show in folder and Delete buttons on every video in the library.",
      "This change log.",
      "Setup shows how much space FFmpeg and ZipClip take.",
    ],
    bg: [
      "Текст, стрелки, рамки и замъгляване върху видеата.",
      "Цветни етикети, предложени акценти и папки на SteelSeries Moments.",
      "Избор къде да се качи линкът: filebin, tmpfiles.org или uguu.me.",
      "Споделените линкове се отварят в браузъра или се изтеглят.",
      "Собствен filebin сървър и източник на обновления.",
      "Избор на резолюция при намаляване на записи и очакваните Mbps.",
      "Запазените клипове са с обединен звук, освен ако не избереш друго.",
      "Двойно щракване върху видео в „Освободи място“ го отваря.",
      "Бутони за папката и за изтриване на всяко видео в библиотеката.",
      "Този списък с промени.",
      "Инсталаторът показва колко място заемат FFmpeg и ZipClip.",
    ],
  },
  {
    version: "0.3.2",
    en: ["Shared links keep a history of everything you have shared."],
    bg: ["Споделени пази история на всичко споделено."],
  },
  {
    version: "0.3.1",
    en: ["Surprise me can pick from all videos, favorites or your clips."],
    bg: ["„Изненадай ме“ избира от всички видеа, любимите или клиповете ти."],
  },
  {
    version: "0.3.0",
    en: [
      "Stats about your recordings.",
      "Shrink old recordings and select several videos at once.",
      "Loudness graphs, GIF and sound export, and export to the clipboard.",
      "Speed, skipping, frame steps and volume in full screen.",
    ],
    bg: [
      "Статистика за записите.",
      "Намаляване на стари записи и избиране на няколко видеа наведнъж.",
      "Графики на звука, GIF и само звук, експортиране в клипборда.",
      "Скорост, прескачане, кадър по кадър и звук на цял екран.",
    ],
  },
  {
    version: "0.2.0",
    en: ["A check for missing video codecs.", "Finished clips can be opened and shared right away."],
    bg: ["Проверка за липсващи видео кодеци.", "Готовите клипове се отварят и споделят веднага."],
  },
  {
    version: "0.1.0",
    en: ["The first version: library, trimming, smaller clips for Discord, links and updates."],
    bg: ["Първата версия: библиотека, изрязване, малки клипове за Discord, линкове и обновления."],
  },
];

const numbers = (v: string) => v.split(".").map(Number);
const compare = (a: string, b: string) => numbers(a).map((n, i) => n - (numbers(b)[i] ?? 0)).find((d) => d !== 0) ?? 0;

/** The entries after `since` (everything when null), up to the installed version. */
export const newerThan = (since: string | null, installed: string) =>
  CHANGELOG.filter((c) => compare(c.version, installed) <= 0 && (since === null || compare(c.version, since) > 0));
