import React from "react";

interface SettingsGroupProps {
  title?: string;
  description?: string;
  children: React.ReactNode;
}

export const SettingsGroup: React.FC<SettingsGroupProps> = ({
  title,
  description,
  children,
}) => {
  return (
    <div>
      {title && (
        <div className="mb-2">
          <h2 className="font-display text-[15px] font-semibold leading-snug">
            {title}
          </h2>
          {description && (
            <p className="mt-0.5 max-w-prose text-[13px] leading-snug text-ink-2">
              {description}
            </p>
          )}
        </div>
      )}
      <div className="sheet overflow-visible">
        <div className="divide-y divide-line">{children}</div>
      </div>
    </div>
  );
};
