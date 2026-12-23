import React from "react";

export const IconButton: React.FC<{
  label: string;
  onClick: () => void;
  disabled?: boolean;
  /** For a button that stays on or off. */
  pressed?: boolean;
  children: React.ReactNode;
}> = ({ label, onClick, disabled, pressed, children }) => (
  <button
    type="button"
    onClick={onClick}
    disabled={disabled}
    title={label}
    aria-label={label}
    aria-pressed={pressed}
    className="flex cursor-pointer items-center justify-center rounded-md p-1.5 text-ink-3 transition-colors hover:text-logo-primary focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary disabled:cursor-not-allowed disabled:text-text/20"
  >
    {children}
  </button>
);
