import React from "react";

export interface TabOption<T extends string = string> {
  id: T;
  label: React.ReactNode;
  title?: string;
}

export interface TabsProps<T extends string = string> {
  items: ReadonlyArray<TabOption<T>>;
  value: T;
  onChange: (value: T) => void;
  size?: "xs" | "sm" | "md";
  surface?: "default" | "subtle";
  className?: string;
}

const sizeClasses: Record<NonNullable<TabsProps["size"]>, { wrapper: string; tab: string }> = {
  xs: { wrapper: "p-0.5 text-[10px]", tab: "px-2 py-0.5" },
  sm: { wrapper: "p-0.5 text-[11px]", tab: "px-2.5 py-1" },
  md: { wrapper: "p-0.5 text-xs", tab: "px-3 py-1" },
};

export function Tabs<T extends string = string>({
  items,
  value,
  onChange,
  size = "sm",
  surface = "default",
  className = "",
}: TabsProps<T>) {
  const s = sizeClasses[size];
  const bgClass = surface === "subtle" ? "bg-surface-subtle" : "bg-surface";

  return (
    <div
      role='tablist'
      className={`inline-flex items-center gap-0.5 rounded-lg border border-surface-border ${bgClass} ${s.wrapper} ${className}`}
    >
      {items.map((item) => {
        const active = item.id === value;
        return (
          <button
            key={item.id}
            type='button'
            role='tab'
            aria-selected={active}
            title={item.title}
            onClick={() => onChange(item.id)}
            className={`${s.tab} rounded-md font-medium transition-colors cursor-pointer ${
              active ? "bg-accent-soft text-accent" : "text-text-secondary hover:text-text-primary"
            }`}
          >
            {item.label}
          </button>
        );
      })}
    </div>
  );
}
