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
  addFavorite: "Add to favorites", removeFavorite: "Remove from favorites", showInFolder: "Show in folder", toBin: "Move to Recycle Bin",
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
  addFavorite: "Добави в любими", removeFavorite: "Махни от любими", showInFolder: "Покажи в папката", toBin: "Премести в кошчето",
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
