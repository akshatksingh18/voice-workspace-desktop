import React, { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type AppStyleApp, type StyleKind } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { normalizeAppName } from "../AppNamesField";
import { APP_KINDS, MAX_OWN_APPS } from "../style/StyleSettings";

interface AppStyleDialogProps {
  /** The program as History shows it ("Slack"); null when closed. */
  appName: string | null;
  onClose: () => void;
}

/**
 * Sets which kind of app (and so which Style) a program from History gets,
 * by adding or changing it under Style's "Your own apps and sites".
 */
export const AppStyleDialog: React.FC<AppStyleDialogProps> = ({
  appName,
  onClose,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const selectId = useId();
  const ownApps: AppStyleApp[] = getSetting("app_style_apps") ?? [];
  const stylesOn = getSetting("app_styles_enabled") ?? false;
  const [browser, setBrowser] = useState(false);
  const [kind, setKind] = useState<StyleKind | null>(null);
  const [current, setCurrent] = useState<StyleKind | null>(null);

  useEffect(() => {
    setKind(null);
    setCurrent(null);
    setBrowser(false);
    if (!appName) return;
    let live = true;
    commands
      .programStyleKind(appName)
      .then((result) => {
        if (!live) return;
        setBrowser(result.browser);
        setKind(result.kind);
        setCurrent(result.kind);
      })
      .catch((error) => {
        console.error("Failed to read the app's kind:", error);
        if (live) {
          setKind("other");
          setCurrent("other");
        }
      });
    return () => {
      live = false;
    };
  }, [appName]);

  const name = appName ? normalizeAppName(appName) : "";
  const listed = ownApps.some((app) => app.name === name);
  const full = !listed && ownApps.length >= MAX_OWN_APPS;
  const canSave =
    !!kind &&
    !browser &&
    !full &&
    kind !== current &&
    !isUpdating("app_style_apps");

  const save = async () => {
    if (!appName || !kind) return;
    await updateSetting("app_style_apps", [
      ...ownApps.filter((app) => app.name !== name),
      { name, kind },
    ]);
    toast.success(
      t("settings.history.appStyle.saved", {
        app: appName,
        kind: t(`style.kinds.${kind}.title`),
      }),
    );
    onClose();
  };

  return (
    <Dialog
      open={appName !== null}
      title={t("settings.history.appStyle.title", { app: appName ?? "" })}
      closeLabel={t("settings.history.close")}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      footer={
        browser ? (
          <Button variant="secondary" onClick={onClose}>
            {t("settings.history.close")}
          </Button>
        ) : (
          <>
            <Button variant="secondary" onClick={onClose}>
              {t("settings.history.cancel")}
            </Button>
            <Button variant="primary" onClick={save} disabled={!canSave}>
              {t("settings.history.appStyle.save")}
            </Button>
          </>
        )
      }
    >
      <div className="space-y-3 text-sm text-ink-2">
        {browser ? (
          <p>{t("settings.history.appStyle.browser", { app: appName })}</p>
        ) : (
          <>
            <label htmlFor={selectId} className="block">
              {t("settings.history.appStyle.label", { app: appName })}
            </label>
            <select
              id={selectId}
              className="w-full rounded-md border border-line bg-wash px-2 py-1.5 text-sm"
              value={kind ?? ""}
              disabled={kind === null}
              onChange={(event) => setKind(event.target.value as StyleKind)}
            >
              {APP_KINDS.map((option) => (
                <option key={option} value={option}>
                  {t(`style.kinds.${option}.title`)}
                </option>
              ))}
            </select>
            {full && <p>{t("settings.history.appStyle.full")}</p>}
          </>
        )}
        {!stylesOn && <p>{t("settings.history.appStyle.off")}</p>}
      </div>
    </Dialog>
  );
};
