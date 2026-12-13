import { StatusTag } from "../../components/StatusTag";
import type { ToolMeta } from "../../lib/types";

interface ToolRegistryListProps {
  tools: ToolMeta[];
  onOpenTool: (toolId: string) => void;
}

export function ToolRegistryList({ tools, onOpenTool }: ToolRegistryListProps) {
  return (
    <section aria-labelledby="registry-heading" className="wb-panel p-4 sm:p-5 space-y-3">
      <div>
        <h2 id="registry-heading" className="text-base font-semibold">
          Tool Modules Registry
        </h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Active modules can be opened directly. Planned modules are listed for roadmap visibility.
        </p>
      </div>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {tools.map((tool) => {
          const isActive = tool.status === "active";
          return (
            <div
              key={tool.id}
              className="flex flex-col justify-between gap-3 rounded-[4px] border p-3.5"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: isActive
                  ? "var(--accent-primary)"
                  : "var(--border-subtle)",
              }}
            >
              <div className="space-y-1.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h3 className="font-semibold text-sm">{tool.name}</h3>
                  <StatusTag
                    tone={isActive ? "ok" : "neutral"}
                    label={isActive ? "ACTIVE" : "Coming soon"}
                  />
                </div>
                <p
                  className="font-mono text-xs"
                  style={{ color: "var(--text-secondary)" }}
                >
                  {tool.category}
                </p>
                <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                  {tool.summary}
                </p>
              </div>

              {isActive && (
                <div>
                  <button
                    type="button"
                    onClick={() => onOpenTool(tool.id)}
                    className="wb-btn-primary text-xs"
                  >
                    Open {tool.name}
                  </button>
                </div>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}
