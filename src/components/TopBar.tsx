import type { RefObject } from "react";
import { ChevronDown, Command, Search, X } from "lucide-react";
import type { AuthState, SyncStatus, TabId } from "../lib/types";
import { Logo } from "./ui";

const subtitles: Record<TabId, string> = {
  clipboard: "smart clipboard",
  snippets: "snippet vault",
  screenshot: "capture & ocr",
  focus: "focus & tracker",
  files: "quick drop",
  settings: "preferences",
};

export function TopBar({
  tab,
  search,
  onSearch,
  searchRef,
  sync,
  auth,
  onHide,
}: {
  tab: TabId;
  search: string;
  onSearch: (value: string) => void;
  searchRef: RefObject<HTMLInputElement>;
  sync: SyncStatus;
  auth: AuthState | null;
  onHide: () => void;
}) {
  const searchable = tab === "clipboard" || tab === "snippets";

  return (
    <header
      data-tauri-drag-region
      className="relative z-20 flex h-[54px] shrink-0 items-center gap-3 border-b border-white/[0.06] pl-3.5 pr-2"
    >
      <div className="flex items-center gap-2.5" data-tauri-drag-region>
        <Logo size={27} />
        <div className="leading-none" data-tauri-drag-region>
          <div className="text-[13px] font-semibold tracking-[-0.01em] text-mist-100">
            OmniDesk
          </div>
          <div className="mt-1 font-mono text-[8.5px] uppercase tracking-[0.2em] text-mist-500">
            utility hub
          </div>
        </div>
      </div>

      <div className="mx-1 h-4 w-px shrink-0 bg-white/[0.07]" />

      {searchable ? (
        <div className="relative flex-1">
          <Search
            size={13}
            className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-mist-500"
          />
          <input
            ref={searchRef}
            value={search}
            onChange={(event) => onSearch(event.target.value)}
            placeholder={
              tab === "clipboard"
                ? "Search clipboard history…"
                : "Search snippets, titles, categories…"
            }
            spellCheck={false}
            className="h-8 w-full rounded-lg border border-white/[0.07] bg-black/25 pl-8 pr-16 text-[12px] text-mist-100 outline-none transition placeholder:text-mist-500 focus:border-citrus-400/40 focus:bg-black/35 focus:ring-2 focus:ring-citrus-400/10"
          />
          <div className="absolute right-2 top-1/2 flex -translate-y-1/2 items-center">
            {search ? (
              <button
                type="button"
                className="icon-btn h-5 w-5"
                onClick={() => onSearch("")}
                title="Clear search"
              >
                <X size={11} />
              </button>
            ) : (
              <span className="flex items-center gap-1 rounded border border-white/[0.08] bg-white/[0.03] px-1.5 py-0.5 font-mono text-[9px] text-mist-500">
                <Command size={9} />K
              </span>
            )}
          </div>
        </div>
      ) : (
        <div className="flex flex-1 items-center gap-2 pl-1 font-mono text-2xs uppercase tracking-[0.18em] text-mist-500">
          <span className="text-mist-300">{tab}</span>
          <span className="text-mist-600">/</span>
          <span>{subtitles[tab]}</span>
        </div>
      )}

      <div className="flex shrink-0 items-center gap-2">
        <div
          className="hidden items-center gap-1.5 rounded-full border border-white/[0.07] bg-white/[0.02] px-2 py-1 sm:flex"
          title={sync.lastError ?? "Supabase sync status"}
        >
          <span
            className={`h-1.5 w-1.5 rounded-full ${
              sync.online
                ? "bg-signal-ok shadow-[0_0_6px_rgba(125,226,168,0.6)]"
                : auth?.authenticated
                  ? "bg-signal-warn"
                  : "bg-mist-500"
            }`}
          />
          <span className="text-[10px] font-medium text-mist-400">
            {sync.online
              ? "Synced"
              : auth?.authenticated
                ? "Queued"
                : "Local"}
          </span>
          {sync.pending > 0 && (
            <span className="font-mono text-[9px] text-mist-500">{sync.pending}</span>
          )}
        </div>

        <button
          type="button"
          onClick={onHide}
          title="Hide (Esc)"
          className="icon-btn h-7 w-7"
        >
          <ChevronDown size={15} />
        </button>
      </div>
    </header>
  );
}
