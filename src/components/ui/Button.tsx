import React from "react";
import { Loader2 } from "lucide-react";

export type ButtonVariant = "primary" | "secondary" | "outline" | "ghost" | "danger";
export type ButtonSize = "xs" | "sm" | "md" | "lg" | "icon" | "icon-sm";

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  isLoading?: boolean;
  fullWidth?: boolean;
  leftIcon?: React.ReactNode;
  rightIcon?: React.ReactNode;
  children?: React.ReactNode;
}

const variantStyles: Record<ButtonVariant, string> = {
  primary: "bg-(--btn-primary-bg) hover:bg-(--btn-primary-hover) text-(--btn-primary-text) font-semibold border border-(--btn-primary-border) shadow-md disabled:hover:bg-(--btn-primary-bg)",
  secondary: "bg-surface text-text-secondary border border-surface-border hover:bg-surface-hover hover:text-text-primary hover:border-border-strong",
  outline: "bg-transparent text-text-secondary border border-surface-border hover:bg-surface-hover hover:text-text-primary hover:border-border-strong",
  ghost: "bg-transparent text-text-secondary hover:text-text-primary hover:bg-surface-hover border border-transparent",
  danger: "bg-danger hover:opacity-90 text-white shadow-sm border border-danger/30 disabled:hover:opacity-100",
};

const sizeStyles: Record<ButtonSize, string> = {
  xs: "h-5.5 px-2 py-0 text-[10px] rounded gap-1",
  sm: "h-8 px-3 py-1.5 text-xs rounded-md gap-1.5",
  md: "h-9 px-3.5 py-2 text-xs rounded-lg gap-2 font-medium",
  lg: "h-10 px-4.5 py-2.5 text-sm rounded-lg gap-2.5 font-semibold",
  icon: "h-9 w-9 p-0 rounded-lg text-xs flex items-center justify-center shrink-0 gap-0",
  "icon-sm": "h-8 w-8 p-0 rounded-lg text-xs flex items-center justify-center shrink-0 gap-0",
};

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  (
    {
      variant = "primary",
      size = "md",
      isLoading = false,
      fullWidth = false,
      leftIcon,
      rightIcon,
      disabled,
      className = "",
      children,
      type = "button",
      ...props
    },
    ref,
  ) => {
    const isButtonDisabled = disabled || isLoading;

    return (
      <button
        ref={ref}
        type={type}
        disabled={isButtonDisabled}
        className={`inline-flex items-center justify-center font-medium transition-colors duration-150 disabled:opacity-50 disabled:cursor-not-allowed select-none cursor-pointer ${fullWidth ? "w-full" : ""} ${variantStyles[variant]} ${sizeStyles[size]} ${className}`}
        {...props}
      >
        {isLoading ? <Loader2 className='w-3.5 h-3.5 animate-spin' /> : leftIcon}
        {children && <span>{children}</span>}
        {!isLoading && rightIcon}
      </button>
    );
  },
);

Button.displayName = "Button";
