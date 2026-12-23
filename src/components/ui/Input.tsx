import React from "react";

interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  variant?: "default" | "compact";
}

export const Input = React.forwardRef<HTMLInputElement, InputProps>(
  ({ className = "", variant = "default", disabled, ...props }, ref) => {
    const baseClasses =
      "px-2 py-1 text-sm bg-background border border-line-strong rounded-md text-start transition-all duration-150";

    const interactiveClasses = disabled
      ? "opacity-60 cursor-not-allowed bg-wash border-line"
      : "hover:border-logo-primary focus:outline-none focus:border-logo-primary focus:ring-1 focus:ring-logo-primary";

    const variantClasses = {
      default: "px-3 py-2",
      compact: "px-2 py-1",
    } as const;

    return (
      <input
        ref={ref}
        className={`${baseClasses} ${variantClasses[variant]} ${interactiveClasses} ${className}`}
        disabled={disabled}
        {...props}
      />
    );
  },
);
Input.displayName = "Input";
