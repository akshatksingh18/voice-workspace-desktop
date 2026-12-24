/** Removing one entry of a list kept in the settings, with an Undo. */
import { toast } from "sonner";
import i18n from "@/i18n";
import type { AppSettings } from "@/bindings";
import { putBack } from "@/lib/utils/putBack";
import { undoToast } from "@/lib/utils/undoToast";
import { useSettingsStore } from "./settingsStore";

type ListKey =
  | "custom_words"
  | "word_replacements"
  | "snippets"
  | "saved_edits"
  | "app_style_apps";
type Entry<K extends ListKey> = NonNullable<AppSettings[K]>[number];

/**
 * Removes the entry at `index`. `name` is what the message calls it, and `key`
 * is what two entries may not share.
 */
export const removeFromList = async <K extends ListKey>(
  setting: K,
  index: number,
  name: string,
  key: (entry: Entry<K>) => string,
) => {
  const { getSetting, updateSetting } = useSettingsStore.getState();
  const list = () => (getSetting(setting) ?? []) as Entry<K>[];
  const write = (entries: Entry<K>[]) =>
    updateSetting(setting, entries as AppSettings[K]);
  const has = (wanted: Entry<K>) =>
    list().some((entry) => key(entry) === key(wanted));
  const failed = () => toast.error(i18n.t("common.notSaved"));

  const removed = list()[index];
  if (removed === undefined) return;
  await write(list().filter((_, i) => i !== index));
  if (has(removed)) return failed();
  undoToast(
    i18n.t("common.removed", { name }),
    async () => {
      const back = putBack(list(), removed, index, key);
      if (!back) return;
      await write(back);
      if (!has(removed)) failed();
    },
    failed,
  );
};
