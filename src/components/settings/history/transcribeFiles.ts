import { ask, open } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import i18n from "@/i18n";
import { commands } from "@/bindings";

// What the file picker offers. Dropped files of any type are still tried.
// No ogg/oga/opus/webm: they're mostly Opus (voice notes), which can't be
// decoded yet, though Vorbis .ogg works if dropped.
const MEDIA_EXTENSIONS = [
  "mp3",
  "m4a",
  "aac",
  "wav",
  "flac",
  "aif",
  "aiff",
  "mp4",
  "m4v",
  "mov",
];

const fileName = (path: string) => path.split(/[\\/]/).pop() || path;

// A longer file is worth a question first: it is read into memory whole and
// can take many minutes.
const LONG_FILE_SECONDS = 2 * 60 * 60;

const hoursAndMinutes = (seconds: number) =>
  `${Math.floor(seconds / 3600)} h ${Math.floor(seconds / 60) % 60} min`;

const wanted = async (path: string): Promise<boolean> => {
  const seconds = await commands.audioFileSeconds(path);
  if (!seconds || seconds <= LONG_FILE_SECONDS) return true;
  return ask(
    i18n.t("settings.history.longFile", {
      name: fileName(path),
      length: hoursAndMinutes(seconds),
    }),
    {
      title: i18n.t("settings.history.longFileTitle"),
      kind: "warning",
      okLabel: i18n.t("settings.history.longFileYes"),
      cancelLabel: i18n.t("settings.history.longFileNo"),
    },
  );
};

// Adds each file to History and queues it to be transcribed. Resolves to
// how many were added.
export const transcribeFiles = async (paths: string[]): Promise<number> => {
  let added = 0;
  for (const path of paths) {
    if (!(await wanted(path))) continue;
    // Its audio is read in full before it appears in History.
    const reading = toast.loading(
      i18n.t("settings.history.readingFile", { name: fileName(path) }),
    );
    let result;
    try {
      result = await commands.transcribeFile(path);
    } finally {
      toast.dismiss(reading);
    }
    if (result.status === "ok") {
      added += 1;
    } else {
      console.error(`Failed to transcribe ${path}:`, result.error);
      toast.error(
        i18n.t("settings.history.fileUnsupported", { name: fileName(path) }),
      );
    }
  }
  return added;
};

const mediaFilters = () => [
  {
    name: i18n.t("settings.history.mediaFiles"),
    extensions: MEDIA_EXTENSIONS,
  },
];

// Asks for one file. Resolves to null if none was picked, or a very long one
// was turned down.
export const pickMediaFile = async (): Promise<string | null> => {
  const path = await open({
    multiple: false,
    directory: false,
    filters: mediaFilters(),
  });
  return path && (await wanted(path)) ? path : null;
};

// Asks for files to transcribe. Resolves to false if nothing was picked.
export const pickAndTranscribeFiles = async (): Promise<boolean> => {
  const selected = await open({
    multiple: true,
    directory: false,
    filters: mediaFilters(),
  });
  if (!selected) return false;
  await transcribeFiles(Array.isArray(selected) ? selected : [selected]);
  return true;
};
