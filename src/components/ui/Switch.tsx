import React from "react";

interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  /** Names the switch for assistive tech when no visible label points at it. */
  ariaLabel?: string;
  /** The id of a visible label that names the switch. */
  ariaLabelledBy?: string;
}

/** The on/off switch on its own; ToggleSwitch puts it in a settings row. */
export const Switch: React.FC<SwitchProps> = ({
  checked,
  onChange,
  disabled = false,
  ariaLabel,
  ariaLabelledBy,
}) => {
  return (
    <label
      className={`flex items-center ${disabled ? "cursor-not-allowed" : "cursor-pointer"}`}
    >
      <input
        type="checkbox"
        aria-label={ariaLabel}
        aria-labelledby={ariaLabelledBy}
        value=""
        className="sr-only peer"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <div className="relative h-[22px] w-10 rounded-[4px] border border-line-strong bg-wash transition-colors peer-focus-visible:ring-2 peer-focus-visible:ring-logo-primary peer-focus-visible:ring-offset-2 peer-focus-visible:ring-offset-background after:absolute after:start-[2px] after:top-[2px] after:h-4 after:w-[15px] after:rounded-[2px] after:bg-ink-3 after:transition-transform after:content-[''] peer-checked:border-background-ui peer-checked:bg-background-ui peer-checked:after:translate-x-[19px] peer-checked:after:bg-white rtl:peer-checked:after:-translate-x-[19px] peer-disabled:opacity-50"></div>
    </label>
  );
};
