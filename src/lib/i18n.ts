import { app } from "./app.svelte";

const en = {
  library: "Library", review: "Keep or delete", space: "Free up space", settings: "Settings",
  welcome: "Let's find your recordings", welcomeFound: "Your NVIDIA recordings are saved here:",
  welcomeNone: "We couldn't find your NVIDIA folder. Choose where your recordings are saved.",
  useFolder: "Use this folder", otherFolder: "Choose another folder", chooseFolder: "Choose folder",
  allGames: "All games", noGame: "Other", everything: "Videos and pictures", videos: "Videos", images: "Pictures", favorites: "Favorites",
  moreFilters: "More filters", clearFilters: "Clear filters", sortBy: "Sort", groupBy: "Group", showOnly: "Show", game: "Game",
  newest: "Newest first", oldest: "Oldest first", largest: "Largest first", smallest: "Smallest first", longest: "Longest first", shortest: "Shortest first", byName: "Name, A to Z",
  gDay: "Group by day", gMonth: "Group by month", gGame: "Group by game", gSize: "Group by size", gLength: "Group by length", gResolution: "Group by resolution", gCodec: "Group by video format", gNone: "No groups",
  size: "Size", length: "Length", resolution: "Resolution", codec: "Video format", any: "Any",
  s0: "Under 100 MB", s1: "100 MB to 1 GB", s2: "1 to 5 GB", s3: "Over 5 GB",
  l0: "Under 30 seconds", l1: "30 seconds to 2 minutes", l2: "2 to 10 minutes", l3: "Over 10 minutes",
  today: "Today", yesterday: "Yesterday", picture: "Picture", unreadable: "Can't be opened",
  emptyTitle: "No recordings yet", emptyText: "Press Alt+F9 in a game to start recording. New videos show up here by themselves.",
  noMatch: "Nothing matches these filters",
  missingTitle: "Your recordings folder can't be found", missingText: "It may be on a drive that isn't connected, or it was moved.", tryAgain: "Try again",
  back: "Back", rename: "Rename", save: "Save", cancel: "Cancel", newName: "New name",
  favorite: "Favorite", addFavorite: "Add to favorites", removeFavorite: "Remove from favorites", showInFolder: "Show in folder", toBin: "Move to Recycle Bin",
  favoriteLocked: "Favorites are protected. Remove it from favorites to delete it.",
  previous: "Previous", next: "Next", date: "Date", file: "File",
  play: "Play", pause: "Pause", mute: "Mute", unmute: "Sound on", fullscreen: "Full screen", position: "Position", volume: "Volume",
  converting: "Preparing the preview", previewFailed: "This video can't be played. It may still be recording, or the file is damaged.", imageFailed: "This picture can't be opened. The file may be damaged.",
  badName: "A name can't be empty or use any of these: < > : \" / \\ | ? *", nameTaken: "Another file already has this name.", fileBusy: "Windows couldn't do that. Close other programs using the file and try again.",
  spaceIntro: "Biggest files first. Tick what you don't need.", selected: "{n} selected, {size}", selectNone: "Clear",
  binNote: "Windows frees the space when you empty the Recycle Bin.", nothingSelected: "Nothing selected", protectedFile: "Favorite, protected",
  binned: "Moved to the Recycle Bin: {n}", binnedSome: "Moved: {n}. Not moved: {left}.", openBin: "Open Recycle Bin",
  reviewIntro: "Pick a group, then go through it one by one.", byMonth: "Month", byGameTab: "Game", bySizeTab: "Size", allLeft: "Everything left",
  leftCount: "{n} to go, {size}", allDone: "All done", reviewAgain: "Go through again", keep: "Keep", del: "Delete", undo: "Undo", stop: "Stop",
  progress: "{n} of {total}", reviewKeys: "Swipe, or use the ← and → keys. Scroll to zoom.", nothingDeletedYet: "Nothing is deleted until the end.",
  waiting: "{n} marked for deletion, {size}", checkThem: "Check and delete", finishTitle: "Ready to clean up", finishText: "Click anything you want to keep after all.",
  finishNone: "Nothing to delete. Everything was kept.", keepAfterAll: "Keep", done: "Done",
  folder: "Recordings folder", change: "Change", language: "Language", appearance: "Appearance", tSystem: "Same as Windows", tLight: "Light", tDark: "Dark",
  accentColor: "Color", accentWindows: "Same as Windows", accentCustom: "Your own color", close: "Close",
  links: "Shared links", editName: "Click to rename", startHandle: "Start of the clip", endHandle: "End of the clip",
  keeping: "Keeping {n} of {total}", startHere: "Start here", endHere: "End here", wholeVideo: "Whole video",
  howBig: "How big should it be?", origQuality: "Original quality", discordFree: "Discord free", extraSmall: "Extra small", ownSize: "Choose a size", under: "Under {n} MB", about: "About {size}",
  qLossless: "No quality loss. Ready in seconds.", qGood: "{h}p, {fps} fps. Will look good.", qSoft: "{h}p, {fps} fps. Will look a bit soft.", qPoor: "{h}p, {fps} fps. Quality will be poor. A shorter clip or a bigger size looks better.",
  quickCut: "Quick cut", exactCut: "Exact cut", quickNote: "Instant. May start up to a second early.", exactNote: "Starts on the exact frame. Takes longer.",
  soundLevel: "Sound: {n}%", micNote: "Your microphone is a separate track. Small versions mix it in.",
  advanced: "Advanced", auto: "Automatic", quality: "Quality", qHigh: "High", qNormal: "Normal", qLow: "Low, smaller file", frameRate: "Frame rate", audio: "Sound",
  aMix: "Game and microphone together", aSeparate: "Separate tracks", aGame: "Game only", aMic: "Microphone only", aNone: "No sound",
  saveCopy: "Save a copy", saveReplace: "Save and delete the original", getLink: "Get a link", linkNote: "Anyone with the link can download or delete the file. It expires in about 7 days.",
  makingClip: "Making your clip", uploading: "Uploading", savedAs: "Saved", dragMe: "Drag this into Discord", linkCopied: "Link copied. Paste it anywhere.", copyAgain: "Copy again", copied: "Link copied",
  originalKept: "The new clip is saved, but the original couldn't be moved. Both files are still there.", replaced: "Saved. The original is in the Recycle Bin.",
  saveFrame: "Save this frame as a picture", frameSaved: "Picture saved", saveJpeg: "Save as a normal picture", jpegNote: "HDR screenshots don't open in most apps. This makes a copy that does.",
  sTrimmed: "(trimmed)", sCopy: "(copy)", sFrame: "(frame)", sJpeg: "(normal)",
  eTooShort: "The clip is too short. Move the handles further apart.", eLimitSmall: "This video is too long for such a small file. Trim it or choose a bigger size.", eDiskFull: "There isn't enough free disk space.", eExport: "The clip couldn't be made. Your original is unchanged.",
  eBusy: "Another clip is still being made. Wait for it to finish.", eOffline: "Can't reach filebin.net. Check your internet connection and try again.", eRefused: "filebin.net refused this file.", eFull: "filebin.net is full right now. Try again later.", eUpload: "The upload didn't finish. Try again.",
  linksIntro: "Files you shared. They disappear by themselves on the date shown.", expires: "Until {date}", deleteUpload: "Delete upload", uploadDeleted: "The upload is deleted. The link no longer works.", noLinks: "Nothing is shared right now",
};
export type Key = keyof typeof en;

const bg: Record<Key, string> = {
  library: "Библиотека", review: "Пази или изтрий", space: "Освободи място", settings: "Настройки",
  welcome: "Да намерим записите ти", welcomeFound: "Записите от NVIDIA се пазят тук:",
  welcomeNone: "Не открихме папката на NVIDIA. Избери къде се пазят записите ти.",
  useFolder: "Използвай тази папка", otherFolder: "Избери друга папка", chooseFolder: "Избери папка",
  allGames: "Всички игри", noGame: "Други", everything: "Видеа и снимки", videos: "Видеа", images: "Снимки", favorites: "Любими",
  moreFilters: "Още филтри", clearFilters: "Изчисти филтрите", sortBy: "Подреждане", groupBy: "Групиране", showOnly: "Покажи", game: "Игра",
  newest: "Първо най-новите", oldest: "Първо най-старите", largest: "Първо най-големите", smallest: "Първо най-малките", longest: "Първо най-дългите", shortest: "Първо най-кратките", byName: "Име, от А до Я",
  gDay: "Групирай по ден", gMonth: "Групирай по месец", gGame: "Групирай по игра", gSize: "Групирай по размер", gLength: "Групирай по дължина", gResolution: "Групирай по резолюция", gCodec: "Групирай по видео формат", gNone: "Без групи",
  size: "Размер", length: "Дължина", resolution: "Резолюция", codec: "Видео формат", any: "Без значение",
  s0: "Под 100 MB", s1: "От 100 MB до 1 GB", s2: "От 1 до 5 GB", s3: "Над 5 GB",
  l0: "Под 30 секунди", l1: "От 30 секунди до 2 минути", l2: "От 2 до 10 минути", l3: "Над 10 минути",
  today: "Днес", yesterday: "Вчера", picture: "Снимка", unreadable: "Не може да се отвори",
  emptyTitle: "Още няма записи", emptyText: "Натисни Alt+F9 в игра, за да започнеш запис. Новите видеа се появяват тук сами.",
  noMatch: "Нищо не отговаря на тези филтри",
  missingTitle: "Папката със записите не е намерена", missingText: "Може да е на диск, който не е свързан, или да е преместена.", tryAgain: "Опитай пак",
  back: "Назад", rename: "Преименувай", save: "Запази", cancel: "Отказ", newName: "Ново име",
  favorite: "Любимо", addFavorite: "Добави в любими", removeFavorite: "Махни от любими", showInFolder: "Покажи в папката", toBin: "Премести в кошчето",
  favoriteLocked: "Любимите са защитени. Махни го от любими, за да го изтриеш.",
  previous: "Предишен", next: "Следващ", date: "Дата", file: "Файл",
  play: "Пусни", pause: "Пауза", mute: "Без звук", unmute: "Включи звука", fullscreen: "Цял екран", position: "Позиция", volume: "Звук",
  converting: "Подготвяме видеото", previewFailed: "Видеото не може да се пусне. Може още да се записва или файлът да е повреден.", imageFailed: "Снимката не може да се отвори. Файлът може да е повреден.",
  badName: "Името не може да е празно или да съдържа: < > : \" / \\ | ? *", nameTaken: "Вече има друг файл с това име.", fileBusy: "Windows не успя да го направи. Затвори другите програми, които използват файла, и опитай пак.",
  spaceIntro: "Първо най-големите файлове. Отметни това, което не ти трябва.", selected: "Избрани: {n}, {size}", selectNone: "Изчисти",
  binNote: "Windows освобождава мястото, когато изпразниш кошчето.", nothingSelected: "Нищо не е избрано", protectedFile: "Любимо, защитено",
  binned: "Преместени в кошчето: {n}", binnedSome: "Преместени: {n}. Непреместени: {left}.", openBin: "Отвори кошчето",
  reviewIntro: "Избери група и я прегледай файл по файл.", byMonth: "Месец", byGameTab: "Игра", bySizeTab: "Размер", allLeft: "Всичко останало",
  leftCount: "Остават {n}, {size}", allDone: "Готово", reviewAgain: "Прегледай пак", keep: "Пази", del: "Изтрий", undo: "Върни", stop: "Спри",
  progress: "{n} от {total}", reviewKeys: "Плъзни или използвай клавишите ← и →. Превърти, за да увеличиш.", nothingDeletedYet: "Нищо не се изтрива до края.",
  waiting: "Отбелязани за изтриване: {n}, {size}", checkThem: "Провери и изтрий", finishTitle: "Готово за почистване", finishText: "Щракни върху това, което все пак искаш да запазиш.",
  finishNone: "Няма нищо за изтриване. Всичко е запазено.", keepAfterAll: "Пази", done: "Готово",
  folder: "Папка със записи", change: "Промени", language: "Език", appearance: "Изглед", tSystem: "Като в Windows", tLight: "Светъл", tDark: "Тъмен",
  accentColor: "Цвят", accentWindows: "Като в Windows", accentCustom: "Твой цвят", close: "Затвори",
  links: "Споделени", editName: "Щракни, за да преименуваш", startHandle: "Начало на клипа", endHandle: "Край на клипа",
  keeping: "Остават {n} от {total}", startHere: "Започни оттук", endHere: "Завърши тук", wholeVideo: "Цялото видео",
  howBig: "Колко голямо да е?", origQuality: "Оригинално качество", discordFree: "Безплатен Discord", extraSmall: "Много малко", ownSize: "Избери размер", under: "Под {n} MB", about: "Около {size}",
  qLossless: "Без загуба на качество. Готово за секунди.", qGood: "{h}p, {fps} fps. Ще изглежда добре.", qSoft: "{h}p, {fps} fps. Ще е леко размазано.", qPoor: "{h}p, {fps} fps. Качеството ще е лошо. По-кратък клип или по-голям размер ще изглежда по-добре.",
  quickCut: "Бързо рязане", exactCut: "Точно рязане", quickNote: "Веднага. Може да започне до секунда по-рано.", exactNote: "Започва от точния кадър. Отнема повече време.",
  soundLevel: "Звук: {n}%", micNote: "Микрофонът ти е на отделна пътека. В малките версии се смесва с играта.",
  advanced: "Разширени", auto: "Автоматично", quality: "Качество", qHigh: "Високо", qNormal: "Нормално", qLow: "Ниско, по-малък файл", frameRate: "Кадри в секунда", audio: "Звук",
  aMix: "Игра и микрофон заедно", aSeparate: "Отделни пътеки", aGame: "Само играта", aMic: "Само микрофонът", aNone: "Без звук",
  saveCopy: "Запази копие", saveReplace: "Запази и изтрий оригинала", getLink: "Вземи линк", linkNote: "Всеки с линка може да изтегли или изтрие файла. Изтича след около 7 дни.",
  makingClip: "Правим клипа", uploading: "Качваме", savedAs: "Запазено", dragMe: "Завлачи това в Discord", linkCopied: "Линкът е копиран. Постави го където искаш.", copyAgain: "Копирай пак", copied: "Линкът е копиран",
  originalKept: "Новият клип е запазен, но оригиналът не можа да се премести. И двата файла са там.", replaced: "Запазено. Оригиналът е в кошчето.",
  saveFrame: "Запази кадъра като снимка", frameSaved: "Снимката е запазена", saveJpeg: "Запази като обикновена снимка", jpegNote: "HDR снимките не се отварят в повечето програми. Това прави копие, което се отваря.",
  sTrimmed: "(изрязано)", sCopy: "(копие)", sFrame: "(кадър)", sJpeg: "(обикновена)",
  eTooShort: "Клипът е твърде кратък. Раздалечи дръжките.", eLimitSmall: "Видеото е твърде дълго за толкова малък файл. Изрежи го или избери по-голям размер.", eDiskFull: "Няма достатъчно място на диска.", eExport: "Клипът не можа да се направи. Оригиналът не е променен.",
  eBusy: "Друг клип още се прави. Изчакай да приключи.", eOffline: "Няма връзка с filebin.net. Провери интернета и опитай пак.", eRefused: "filebin.net отказа този файл.", eFull: "filebin.net е пълен в момента. Опитай по-късно.", eUpload: "Качването не завърши. Опитай пак.",
  linksIntro: "Файлове, които са споделени. Изчезват сами на посочената дата.", expires: "До {date}", deleteUpload: "Изтрий качения файл", uploadDeleted: "Каченият файл е изтрит. Линкът вече не работи.", noLinks: "В момента нищо не е споделено",
};

export function t(key: Key, vars: Record<string, string | number> = {}): string {
  return (app.settings.lang === "bg" ? bg : en)[key].replace(/\{(\w+)\}/g, (_, v) => String(vars[v] ?? ""));
}

/** Turns an error code from the backend into words. */
export function errorText(e: unknown): string {
  const code = String(e);
  if (code === "bad-name") return t("badName");
  if (code === "name-taken") return t("nameTaken");
  return t("fileBusy");
}

const exportErrors: Record<string, Key> = {
  "too-short": "eTooShort", "limit-too-small": "eLimitSmall", "too-big": "eLimitSmall", "disk-full": "eDiskFull", busy: "eBusy", favorite: "favoriteLocked",
  "no-connection": "eOffline", "upload-refused": "eRefused", "upload-full": "eFull", "upload-failed": "eUpload",
};
export function exportError(e: unknown): string {
  const known = exportErrors[String(e)];
  if (!known) console.error("export", e);
  return t(known ?? "eExport");
}
