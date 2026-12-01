import React from "react";

export interface CheckboxProps extends Omit<React.InputHTMLAttributes<HTMLInputElement>, "type"> {
  label?: React.ReactNode;
  variant?: "accent" | "danger";
}

export const Checkbox = React.forwardRef<HTMLInputElement, CheckboxProps>(
  ({ label, variant = "accent", className = "", id, ...props }, ref) => {
    const generatedId = React.useId();
    const inputId = id ?? generatedId;
    const accentClass = variant === "danger" ? "accent-danger" : "accent-accent";

    return (
      <label
        htmlFor={inputId}
        className={`inline-flex items-center gap-2 text-xs text-text-secondary cursor-pointer select-none ${className}`}
      >
        <input
          ref={ref}
          id={inputId}
          type='checkbox'
          className={`rounded border-surface-border ${accentClass} cursor-pointer`}
          {...props}
        />
        {label && <span>{label}</span>}
      </label>
    );
  },
);

Checkbox.displayName = "Checkbox";
