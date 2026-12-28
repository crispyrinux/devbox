export interface TabItem<T extends string> {
  id: T;
  label: string;
  index?: string;
}

interface TabsProps<T extends string> {
  ariaLabel: string;
  items: Array<TabItem<T>>;
  activeId: T;
  onChange: (id: T) => void;
  className?: string;
}

export function Tabs<T extends string>({
  ariaLabel,
  items,
  activeId,
  onChange,
  className = "",
}: TabsProps<T>) {
  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      className={`flex flex-wrap items-center gap-1.5 ${className}`}
    >
      {items.map((item) => {
        const active = item.id === activeId;
        return (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => onChange(item.id)}
            className="min-h-[44px] cursor-pointer border px-3.5 py-2 text-sm font-medium transition-colors"
            style={
              active
                ? {
                    backgroundColor: "var(--accent-primary)",
                    borderColor: "var(--accent-primary)",
                    color: "var(--accent-on-primary)",
                    borderRadius: "var(--radius-control)",
                  }
                : {
                    backgroundColor: "var(--surface-card)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--ink-primary)",
                    borderRadius: "var(--radius-control)",
                  }
            }
          >
            {item.index && (
              <span
                className="mr-1.5 font-mono text-xs tabular-nums"
                style={{
                  color: active ? "var(--accent-on-primary)" : "var(--ink-muted)",
                }}
              >
                {item.index}
              </span>
            )}
            {item.label}
          </button>
        );
      })}
    </div>
  );
}
