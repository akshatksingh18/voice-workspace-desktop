import React, { useRef } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useOsType } from "../../hooks/useOsType";
import { usePressAway } from "../../hooks/usePressAway";
import { useSettings } from "../../hooks/useSettings";
import { useShortcutCapture } from "../../hooks/useShortcutCapture";
import { formatKeyCombination } from "../../lib/utils/keyboard";
import { CapturedKeys, Keycaps, captureHintKey } from "../shared/Keycaps";
import { Button } from "../ui/Button";

interface ShortcutKeysProps {
  binding: string;
  suggested: string;
  /** What the keys do, by whether some are picked. */
  hint: (picked: boolean) => string;
}

/** The keys of a shortcut that has none until the user picks some. */
export const ShortcutKeys: React.FC<ShortcutKeysProps> = ({
  binding,
  suggested,
  hint,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateBinding, resetBinding } = useSettings();
  const osType = useOsType();
  const { capturing, partial, start, cancel } = useShortcutCapture(
    binding,
    osType,
    { escapeCancels: true },
  );
  const area = useRef<HTMLDivElement>(null);
  usePressAway(capturing, area, cancel);

  const keys = getSetting("bindings")?.[binding]?.current_binding ?? "";

  return (
    <div
      ref={area}
      className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-3"
    >
      {capturing ? (
        <CapturedKeys partial={partial} osType={osType} />
      ) : (
        keys && <Keycaps binding={keys} osType={osType} />
      )}
      <p
        role={capturing ? "status" : undefined}
        className="min-w-40 max-w-[44ch] flex-1 text-[13px] leading-snug text-ink-2"
      >
        {capturing ? t(captureHintKey(partial)) : hint(!!keys)}
      </p>
      {!capturing && (
        <div className="flex w-full gap-2">
          {!keys && (
            <Button
              onClick={() =>
                updateBinding(binding, suggested).catch((error) =>
                  toast.error(
                    t("settings.general.shortcut.errors.set", {
                      error: String(error),
                    }),
                  ),
                )
              }
            >
              {t("commandsPage.useKeys", {
                keys: formatKeyCombination(suggested, osType),
              })}
            </Button>
          )}
          <Button variant="secondary" onClick={start}>
            {t(keys ? "commandsPage.changeKeys" : "commandsPage.otherKeys")}
          </Button>
          {keys && (
            <Button variant="ghost" onClick={() => resetBinding(binding)}>
              {t("commandsPage.removeKeys")}
            </Button>
          )}
        </div>
      )}
    </div>
  );
};
