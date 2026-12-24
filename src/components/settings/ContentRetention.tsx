import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { useSettings } from "../../hooks/useSettings";
import type { KeepFor } from "@/bindings";

type Target = "meetings" | "notes" | "trash";

const SETTING = {
  meetings: "meeting_retention",
  notes: "note_retention",
  trash: "note_trash_retention",
} as const;

/** Longest first: a choice later in the list keeps less. */
const ORDER: KeepFor[] = ["forever", "year1", "days90", "days30", "days7"];

interface ContentRetentionProps {
  target: Target;
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/**
 * How long meetings, notes or what is in the trash are kept. Keeping less asks
 * first, because what is older is deleted at once and on every start.
 */
export const ContentRetention: React.FC<ContentRetentionProps> = React.memo(
  ({ target, descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const key = SETTING[target];
    const current: KeepFor = getSetting(key) ?? "forever";
    const [asking, setAsking] = useState<KeepFor | null>(null);

    const options = ORDER.map((value) => ({
      value,
      label: t(`settings.retention.options.${value}`),
    }));

    const choose = (value: string) => {
      const next = value as KeepFor;
      if (next === current) return;
      if (ORDER.indexOf(next) > ORDER.indexOf(current)) setAsking(next);
      else void updateSetting(key, next);
    };

    const confirm = async () => {
      if (asking) await updateSetting(key, asking);
      setAsking(null);
    };

    return (
      <>
        <SettingContainer
          title={t(`settings.retention.${target}.title`)}
          description={t(`settings.retention.${target}.description`)}
          descriptionMode={descriptionMode}
          grouped={grouped}
        >
          <Dropdown
            options={options}
            selectedValue={current}
            onSelect={choose}
            disabled={isUpdating(key)}
          />
        </SettingContainer>
        <Dialog
          open={asking !== null}
          title={t(`settings.retention.${target}.confirmTitle`, {
            period: asking ? t(`settings.retention.options.${asking}`) : "",
          })}
          closeLabel={t("settings.history.close")}
          onOpenChange={(open) => {
            if (!open) setAsking(null);
          }}
          footer={
            <>
              <Button variant="secondary" onClick={() => setAsking(null)}>
                {t("settings.history.cancel")}
              </Button>
              <Button variant="danger" onClick={confirm}>
                {t("settings.retention.confirm")}
              </Button>
            </>
          }
        >
          <p className="text-sm text-ink-2">
            {t(`settings.retention.${target}.confirmBody`)}
          </p>
        </Dialog>
      </>
    );
  },
);

ContentRetention.displayName = "ContentRetention";
