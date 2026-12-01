import React from "react";

export interface LabelProps extends React.LabelHTMLAttributes<HTMLLabelElement> {
  required?: boolean;
}

export const Label = React.forwardRef<HTMLLabelElement, LabelProps>(
  ({ className = "", children, required, ...props }, ref) => {
    return (
      <label
        ref={ref}
        className={`block text-[11px] font-medium text-text-secondary select-none ${className}`}
        {...props}
      >
        {children}
        {required && <span className='text-danger ml-0.5'>*</span>}
      </label>
    );
  },
);

Label.displayName = "Label";
