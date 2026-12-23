import React from "react";
import { useTranslation } from "react-i18next";
import { TEXT_SIZES, useTextSize } from "@/lib/utils/textSize";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";

/** How large the window draws everything. */
export const TextSize: React.FC<{ grouped?: boolean }> = ({
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { size, setSize } = useTextSize();
  return (
    <SettingContainer
      title={t("textSize.title")}
      description={t("textSize.description")}
      descriptionMode="tooltip"
      grouped={grouped}
    >
      <Dropdown
        options={TEXT_SIZES.map((value) => ({
          value: String(value),
          label: t("textSize.percent", { value }),
        }))}
        selectedValue={String(size)}
        onSelect={(value) => setSize(Number(value))}
      />
    </SettingContainer>
  );
};
