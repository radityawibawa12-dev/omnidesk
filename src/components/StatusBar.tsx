import { hostname } from "../lib/format";
import type { AuthState, Settings, SyncStatus } from "../lib/types";

export function StatusBar({
  sync,
  auth,
  settings,
  version,
  preview,
}: {
  sync: SyncStatus;
  auth: AuthState | null;
  settings: Settings | null;
  version: string;
  preview: boolean;
}) {
  const statusText = sync.online
    ? sync.pending > 0
      ? `Synced · ${sync.pending} queued`
      : "All changes synced"
    : auth?.authenticated
      ? sync.pending > 0
        ? `Offline · ${sync.pending} queued`
        : "Waiting for network"
      : "Local only · sign in to sync";

  return (
    <footer className="relative z-10 flex h-[30px] shrink-0 items-center gap-3 border-t border-white/[0.055] px-3 font-mono text-[9.5px] uppercase tracking-[0.12em] text-mist-500">
      <div className="flex min-w-0 items-center gap-1.5">
        <span
          className={`h-1.5 w-1.5 shrink-0 rounded-full ${
            sync.online
              ? "bg-signal-ok shadow-[0_0_6px_rgba(125,226,168,0.55)]"
              : auth?.authenticated
                ? "bg-signal-warn"
                : "bg-mist-500"
          }`}
        />
        <span className="truncate normal-case tracking-normal text-mist-400">
          {statusText}
        </span>
      </div>

      <span className="h-3 w-px bg-white/[0.07]" />

      <div className="hidden min-w-0 items-center gap-1.5 md:flex">
        <span className="truncate text-mist-400">
          {settings?.deviceName ?? "windows-pc"}
        </span>
        {settings?.supabaseUrl && (
          <>
            <span className="text-mist-600">·</span>
            <span className="truncate text-mist-500">
              {hostname(settings.supabaseUrl)}
            </span>
          </>
        )}
      </div>

      <div className="ml-auto flex shrink-0 items-center gap-2">
        {preview && (
          <span className="rounded border border-signal-info/25 bg-signal-info/[0.08] px-1.5 py-0.5 text-[8.5px] tracking-[0.14em] text-signal-info">
            preview
          </span>
        )}
        <span className="hidden items-center gap-1 sm:flex">
          <span className="kbd h-4">Alt</span>
          <span className="kbd h-4">Space</span>
          <span>toggle</span>
        </span>
        <span className="text-mist-600">v{version}</span>
      </div>
    </footer>
  );
}
