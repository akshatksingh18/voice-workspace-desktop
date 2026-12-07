import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Copy } from "lucide-react";
import { commands, events, type HistoryEntry } from "@/bindings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { Button } from "../../ui/Button";
import { useSettings } from "../../../hooks/useSettings";
import { useOsType } from "../../../hooks/useOsType";
import { useModelStore } from "../../../stores/modelStore";
import { formatKeyCombination } from "../../../lib/utils/keyboard";
import { copyToClipboard } from "../history/clipboard";
import { historyDeliveryText } from "../history/deliveryText";
import { formatDateTime } from "@/utils/dateFormat";

// History rows to scan for the newest one that has text.
const RECENT_ENTRIES = 5;

const Row: React.FC<{ label: string; children: React.ReactNode }> = ({
  label,
  children,
}) => (
  <div className="px-4 py-3 flex items-start gap-4">
    <div className="w-32 shrink-0 text-sm text-ink-3">{label}</div>
    <div className="min-w-0 flex-1 text-sm">{children}</div>
  </div>
);

/** What the app is ready to do, with which microphone, and what it last typed. */
export const StatusPanel: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { getSetting, audioDevices } = useSettings();
  const osType = useOsType();
  const { currentModel, models } = useModelStore();
  const romanHinglish = getSetting("roman_hinglish_enabled") ?? false;
  const [last, setLast] = useState<HistoryEntry | null>(null);
  const [copied, setCopied] = useState(false);

  const loadLast = useCallback(async () => {
    try {
      const result = await commands.getHistoryEntries(
        null,
        RECENT_ENTRIES,
        null,
      );
      if (result.status === "ok") {
        setLast(
          result.data.entries.find((entry) =>
            historyDeliveryText(entry, romanHinglish)?.trim(),
          ) ?? null,
        );
      }
    } catch (error) {
      console.error("Failed to load the last dictation:", error);
    }
  }, [romanHinglish]);

  useEffect(() => {
    loadLast();
    const unlisten = events.historyUpdatePayload.listen(() => loadLast());
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [loadLast]);

  const bindings = getSetting("bindings") ?? {};
  const shortcut = (id: string) => {
    const binding = bindings[id]?.current_binding;
    return binding ? formatKeyCombination(binding, osType) : null;
  };
  const dictateKey = shortcut("transcribe");
  const pasteLastKey = shortcut("paste_last");

  const model = models.find((m) => m.id === currentModel);
  const ready = !!model?.is_downloaded;

  const selected = getSetting("selected_microphone") || "Default";
  const isDefault = selected.toLowerCase() === "default";
  const systemDefault = audioDevices.find(
    (device) => device.is_default && device.name.toLowerCase() !== "default",
  )?.name;
  const microphone = isDefault
    ? systemDefault
      ? t("settings.status.defaultMicrophone", { name: systemDefault })
      : t("settings.status.systemDefault")
    : selected;

  const lastText = last ? historyDeliveryText(last, romanHinglish) : undefined;

  const handleCopy = async () => {
    if (!lastText) return;
    if (await copyToClipboard(lastText)) {
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    }
  };

  return (
    <SettingsGroup title={t("settings.status.title")}>
      <Row label={t("settings.status.dictation")}>
        {ready ? (
          <span>
            <span className="font-medium">{t("settings.status.ready")}</span>
            {dictateKey && (
              <>
                {" — "}
                {t("settings.status.pressToDictate", { shortcut: dictateKey })}
              </>
            )}
          </span>
        ) : (
          <span className="text-ink-2">{t("settings.status.noModel")}</span>
        )}
        {model && <div className="text-xs text-ink-3">{model.name}</div>}
      </Row>
      <Row label={t("settings.status.microphone")}>
        <span className="break-words">{microphone}</span>
      </Row>
      <Row label={t("settings.status.lastDictation")}>
        {last && lastText ? (
          <div className="space-y-2">
            <p className="line-clamp-3 break-words whitespace-pre-wrap">
              {lastText}
            </p>
            <div className="flex flex-wrap items-center gap-3">
              <Button
                onClick={handleCopy}
                variant="secondary"
                size="sm"
                className="inline-flex items-center gap-1"
              >
                {copied ? (
                  <Check className="w-3.5 h-3.5" />
                ) : (
                  <Copy className="w-3.5 h-3.5" />
                )}
                {copied
                  ? t("settings.status.copied")
                  : t("settings.status.copy")}
              </Button>
              <span className="text-xs text-ink-3">
                {formatDateTime(String(last.timestamp), i18n.language)}
              </span>
              {pasteLastKey && (
                <span className="text-xs text-ink-3">
                  {t("settings.status.pasteAgainHint", {
                    shortcut: pasteLastKey,
                  })}
                </span>
              )}
            </div>
          </div>
        ) : (
          <span className="text-ink-2">{t("settings.status.nothingYet")}</span>
        )}
      </Row>
    </SettingsGroup>
  );
};
