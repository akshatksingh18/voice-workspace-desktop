import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "../../hooks/useOsType";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import type { OverlayPosition, OverlayStyle } from "@/bindings";

interface ShowOverlayProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

export const ShowOverlay: React.FC<ShowOverlayProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const osType = useOsType();
    const { getSetting, updateSetting, isUpdating } = useSettings();

    const styleOptions = [
      {
        value: "none",
        label: t("settings.advanced.overlay.style.options.none"),
      },
      {
        value: "minimal",
        label: t("settings.advanced.overlay.style.options.minimal"),
      },
      {
        value: "live",
        label: t("settings.advanced.overlay.style.options.live"),
      },
    ];

    const positionOptions = [
      {
        value: "bottom",
        label: t("settings.advanced.overlay.position.options.bottom"),
      },
      {
        value: "top",
        label: t("settings.advanced.overlay.position.options.top"),
      },
    ];

    // Dragged elsewhere, the bar is at none of these.
    const along = getSetting("bar_along") ?? 0.5;
    const placeOptions = [
      { value: "0", label: t("settings.advanced.overlay.place.options.left") },
      {
        value: "0.5",
        label: t("settings.advanced.overlay.place.options.middle"),
      },
      { value: "1", label: t("settings.advanced.overlay.place.options.right") },
    ];
    if (!placeOptions.some(({ value }) => value === String(along))) {
      placeOptions.push({
        value: String(along),
        label: t("settings.advanced.overlay.place.options.dragged"),
      });
    }

    const selectedStyle = (getSetting("overlay_style") ||
      "live") as OverlayStyle;
    // Only "top" and "bottom" are selectable; anything else (empty, or a legacy
    // "none" from before the position was retired) falls back to "bottom".
    const selectedPosition: OverlayPosition =
      getSetting("overlay_position") === "top" ? "top" : "bottom";

    return (
      <>
        <SettingContainer
          title={t("settings.advanced.overlay.style.title")}
          description={t("settings.advanced.overlay.style.description")}
          descriptionMode={descriptionMode}
          grouped={grouped}
        >
          <Dropdown
            options={styleOptions}
            selectedValue={selectedStyle}
            onSelect={(value) =>
              updateSetting("overlay_style", value as OverlayStyle)
            }
            disabled={isUpdating("overlay_style")}
          />
        </SettingContainer>

        {selectedStyle !== "none" && (
          <SettingContainer
            title={t("settings.advanced.overlay.position.title")}
            description={t("settings.advanced.overlay.position.description")}
            descriptionMode={descriptionMode}
            grouped={grouped}
          >
            <Dropdown
              options={positionOptions}
              selectedValue={selectedPosition}
              onSelect={(value) =>
                updateSetting("overlay_position", value as OverlayPosition)
              }
              disabled={isUpdating("overlay_position")}
            />
          </SettingContainer>
        )}

        {selectedStyle !== "none" && osType === "windows" && (
          <SettingContainer
            title={t("settings.advanced.overlay.place.title")}
            description={t("settings.advanced.overlay.place.description")}
            descriptionMode={descriptionMode}
            grouped={grouped}
          >
            <Dropdown
              options={placeOptions}
              selectedValue={String(along)}
              onSelect={(value) => updateSetting("bar_along", Number(value))}
              disabled={isUpdating("bar_along")}
            />
          </SettingContainer>
        )}

        {selectedStyle !== "none" && osType === "windows" && (
          <ToggleSwitch
            checked={getSetting("resting_bar") ?? true}
            onChange={(enabled) => updateSetting("resting_bar", enabled)}
            isUpdating={isUpdating("resting_bar")}
            label={t("settings.advanced.overlay.resting.label")}
            description={t("settings.advanced.overlay.resting.description")}
            descriptionMode={descriptionMode}
            grouped={grouped}
          />
        )}
      </>
    );
  },
);
