import {
  BookMarked,
  Clipboard,
  FolderUp,
  ScanLine,
  Settings2,
  Timer,
} from "lucide-react";
import clsx from "clsx";
import type { Stats, TabId } from "../lib/types";

const items: Array<{ id: TabId; label: string; icon: typeof Clipboard; key: string }> = [
  { id: "clipboard", label: "Clipboard", icon: Clipboard, key: "1" },
  { id: "snippets", label: "Snippets", icon: BookMarked, key: "2" },
  { id: "screenshot", label: "Screenshot", icon: ScanLine, key: "3" },
  { id: "focus", label: "Focus", icon: Timer, key: "4" },
  { id: "files", label: "File drop", icon: FolderUp, key: "5" },
];

export function Sidebar({
  active,
  onChange,
  stats,
  pending,
}: {
  active: TabId;
  onChange: (tab: TabId) => void;
  stats: Stats;
  pending: number;
}) {
  const count = (id: TabId) =>
    id === "clipboard" ? stats.clips : id === "snippets" ? stats.snippets : 0;

  return (
    <aside className="relative z-10 flex w-[60px] shrink-0 flex-col items-center border-r border-white/[0.055] py-3">
      <nav className="flex flex-col items-center gap-1.5">
        {items.map((item) => {
          const Icon = item.icon;
          const badge = count(item.id);
          return (
            <button
              key={item.id}
              type="button"
              data-active={active === item.id}
              onClick={() => onChange(item.id)}
              title={`${item.label}  ·  Ctrl+${item.key}`}
              className="rail-item"
            >
              <Icon size={16} strokeWidth={1.7} />
              {badge > 0 && item.id !== "focus" && item.id !== "screenshot" && (
                <span
                  className={clsx(
                    "absolute right-1.5 top-1.5 h-1 w-1 rounded-full",
                    active === item.id ? "bg-citrus-300" : "bg-mist-500/70",
                  )}
                />
              )}
            </button>
          );
        })}
      </nav>

      <div className="mt-auto flex flex-col items-center gap-2">
        {pending > 0 && (
          <div
            className="flex h-5 min-w-5 items-center justify-center rounded-full border border-signal-warn/25 bg-signal-warn/[0.08] px-1 font-mono text-[9px] text-signal-warn"
            title={`${pending} changes waiting to sync`}
          >
            {pending > 99 ? "99" : pending}
          </div>
        )}
        <div className="h-px w-5 bg-white/[0.07]" />
        <button
          type="button"
          data-active={active === "settings"}
          onClick={() => onChange("settings")}
          title="Settings  ·  Ctrl+6"
          className="rail-item"
        >
          <Settings2 size={16} strokeWidth={1.7} />
        </button>
      </div>
    </aside>
  );
}
