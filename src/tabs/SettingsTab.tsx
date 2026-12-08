import { useEffect, useState, type ReactNode } from "react";
import {
  Check,
  Cloud,
  Database,
  Eye,
  EyeOff,
  FolderOpen,
  Keyboard,
  LogOut,
  Mail,
  RefreshCw,
  Rocket,
  Save,
  ShieldCheck,
  Timer,
  User,
} from "lucide-react";
import clsx from "clsx";
import { api } from "../lib/api";
import { relativeTime } from "../lib/format";
import type { AuthState, Settings, SyncStatus } from "../lib/types";
import { Button, SectionLabel, Spinner, Toggle } from "../components/ui";

export function SettingsTab({
  settings,
  auth,
  sync,
  version,
  onSaved,
  onAuth,
  onToast,
}: {
  settings: Settings;
  auth: AuthState;
  sync: SyncStatus;
  version: string;
  onSaved: (next: Settings) => void;
  onAuth: (next: AuthState) => void;
  onToast: (message: string, tone?: "default" | "success" | "danger") => void;
}) {
  const [form, setForm] = useState<Settings>(settings);
  const [saving, setSaving] = useState(false);
  const [showKey, setShowKey] = useState(false);
  const [syncing, setSyncing] = useState(false);

  const [mode, setMode] = useState<"signin" | "signup">("signin");
  const [email, setEmail] = useState(settings.email ?? "");
  const [password, setPassword] = useState("");
  const [authBusy, setAuthBusy] = useState(false);
  const [authError, setAuthError] = useState<string | null>(null);

  useEffect(() => {
    setForm(settings);
    setEmail((current) => current || settings.email);
  }, [settings]);

  const dirty = JSON.stringify(form) !== JSON.stringify(settings);
  const update = <K extends keyof Settings>(key: K, value: Settings[K]) =>
    setForm((current) => ({ ...current, [key]: value }));

  const save = async () => {
    setSaving(true);
    try {
      const next = await api.saveSettings(form);
      onSaved(next);
      onToast("Preferences saved", "success");
    } catch (error) {
      onToast(String(error), "danger");
    } finally {
      setSaving(false);
    }
  };

  const submitAuth = async () => {
    setAuthBusy(true);
    setAuthError(null);
    try {
      if (mode === "signin") {
        const next = await api.signIn(email.trim(), password);
        onAuth(next);
        setPassword("");
        onToast("Signed in · sync enabled", "success");
      } else {
        const outcome = await api.signUp(email.trim(), password);
        if (outcome.needsConfirmation) {
          onToast("Check your email to confirm the account", "success");
        } else {
          onAuth(outcome.auth);
          onToast("Account created", "success");
        }
        setPassword("");
      }
    } catch (error) {
      setAuthError(String(error));
    } finally {
      setAuthBusy(false);
    }
  };

  const signOut = async () => {
    try {
      const next = await api.signOut();
      onAuth(next);
      onToast("Signed out · local vault stays on this device");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const syncNow = async () => {
    setSyncing(true);
    try {
      const status = await api.syncNow();
      if (status.lastError) {
        onToast(status.lastError, "danger");
      } else {
        onToast(
          status.pending > 0
            ? `${status.pending} changes still queued`
            : "Everything is up to date",
          "success",
        );
      }
    } catch (error) {
      onToast(String(error), "danger");
    } finally {
      setSyncing(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-start justify-between px-4 pb-2.5 pt-3.5">
        <div>
          <h1 className="text-[17px] font-semibold tracking-[-0.01em] text-mist-100">
            Settings
          </h1>
          <p className="mt-0.5 text-[11px] text-mist-500">
            Account, capture behaviour and the Supabase connection.
          </p>
        </div>
        <div className="flex items-center gap-2">
          {dirty && (
            <span className="flex items-center gap-1 font-mono text-[9px] uppercase tracking-[0.12em] text-signal-warn">
              <span className="h-1 w-1 rounded-full bg-signal-warn" /> unsaved
            </span>
          )}
          <Button variant="primary" onClick={() => void save()} disabled={!dirty || saving}>
            {saving ? <Spinner /> : <Save size={12} />} Save changes
          </Button>
        </div>
      </div>

      <div className="scroll-area min-h-0 flex-1 overflow-y-auto px-4 pb-4">
        <div className="grid grid-cols-2 gap-3">
          <section className="surface flex flex-col p-3.5">
            <SectionLabel
              trailing={
                <ShieldCheck
                  size={12}
                  className={auth.authenticated ? "text-signal-ok" : "text-mist-500"}
                />
              }
            >
              account
            </SectionLabel>

            {auth.authenticated ? (
              <div className="flex flex-1 flex-col">
                <div className="flex items-center gap-2.5">
                  <span className="flex h-9 w-9 items-center justify-center rounded-full border border-citrus-400/25 bg-citrus-400/[0.08] font-mono text-[13px] text-citrus-300">
                    {(auth.email?.[0] ?? "U").toUpperCase()}
                  </span>
                  <div className="min-w-0">
                    <p className="truncate text-[12px] font-medium text-mist-100">
                      {auth.email}
                    </p>
                    <p className="truncate font-mono text-[9px] text-mist-600">
                      {auth.userId?.slice(0, 18)}…
                    </p>
                  </div>
                </div>
                <div className="mt-3 flex items-center gap-2 rounded-md border border-signal-ok/20 bg-signal-ok/[0.05] px-2 py-1.5 text-[10.5px] text-signal-ok">
                  <Check size={11} /> Session encrypted with Windows DPAPI
                </div>
                <div className="mt-auto pt-3">
                  <Button variant="ghost" onClick={() => void signOut()}>
                    <LogOut size={12} /> Sign out
                  </Button>
                </div>
              </div>
            ) : (
              <form
                className="flex flex-1 flex-col gap-2"
                onSubmit={(event) => {
                  event.preventDefault();
                  void submitAuth();
                }}
              >
                <div className="mb-0.5 flex gap-1">
                  {(["signin", "signup"] as const).map((item) => (
                    <button
                      key={item}
                      type="button"
                      onClick={() => {
                        setMode(item);
                        setAuthError(null);
                      }}
                      className={clsx(
                        "rounded-md px-2 py-0.5 text-[10.5px] font-medium",
                        mode === item
                          ? "bg-white/[0.07] text-mist-100"
                          : "text-mist-500 hover:text-mist-300",
                      )}
                    >
                      {item === "signin" ? "Sign in" : "Create account"}
                    </button>
                  ))}
                </div>

                <label className="relative block">
                  <Mail
                    size={11}
                    className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-mist-500"
                  />
                  <input
                    type="email"
                    required
                    autoComplete="email"
                    className="field h-8 pl-7 text-[11.5px]"
                    placeholder="you@domain.com"
                    value={email}
                    onChange={(event) => setEmail(event.target.value)}
                  />
                </label>
                <input
                  type="password"
                  required
                  minLength={6}
                  autoComplete={mode === "signin" ? "current-password" : "new-password"}
                  className="field h-8 text-[11.5px]"
                  placeholder={mode === "signin" ? "Password" : "Password (min. 6 chars)"}
                  value={password}
                  onChange={(event) => setPassword(event.target.value)}
                />
                {authError && (
                  <p className="break-words rounded border border-signal-danger/20 bg-signal-danger/[0.06] px-2 py-1 text-[10px] leading-relaxed text-signal-danger">
                    {authError}
                  </p>
                )}
                <Button
                  type="submit"
                  variant="primary"
                  className="mt-auto"
                  disabled={authBusy || !email || password.length < 6}
                >
                  {authBusy ? <Spinner /> : <User size={12} />}
                  {mode === "signin" ? "Sign in" : "Create account"}
                </Button>
              </form>
            )}
          </section>

          <section className="surface p-3.5">
            <SectionLabel
              trailing={
                <span
                  className={clsx(
                    "font-mono text-[9px] uppercase tracking-[0.1em]",
                    sync.online ? "text-signal-ok" : "text-mist-500",
                  )}
                >
                  {sync.online ? "online" : "offline"}
                </span>
              }
            >
              connection
            </SectionLabel>

            <div className="space-y-2">
              <label className="block">
                <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.12em] text-mist-500">
                  Project URL
                </span>
                <input
                  className="field h-8 font-mono text-[10px]"
                  value={form.supabaseUrl}
                  onChange={(event) => update("supabaseUrl", event.target.value)}
                  spellCheck={false}
                />
              </label>
              <label className="block">
                <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.12em] text-mist-500">
                  Anon key
                </span>
                <div className="relative">
                  <input
                    type={showKey ? "text" : "password"}
                    className="field h-8 pr-8 font-mono text-[10px]"
                    value={form.anonKey}
                    onChange={(event) => update("anonKey", event.target.value)}
                    spellCheck={false}
                  />
                  <button
                    type="button"
                    className="icon-btn absolute right-1 top-1/2 h-6 w-6 -translate-y-1/2"
                    onClick={() => setShowKey((value) => !value)}
                    title={showKey ? "Hide key" : "Show key"}
                  >
                    {showKey ? <EyeOff size={11} /> : <Eye size={11} />}
                  </button>
                </div>
              </label>

              <div className="flex items-center justify-between rounded-md border border-white/[0.055] bg-white/[0.02] px-2 py-1.5 font-mono text-[9px] text-mist-500">
                <span>{sync.pending} queued</span>
                <span>{sync.lastSync ? relativeTime(sync.lastSync) : "never synced"}</span>
              </div>

              <Button className="w-full" onClick={() => void syncNow()} disabled={!auth.authenticated || syncing}>
                {syncing ? <Spinner /> : <RefreshCw size={12} />} Sync now
              </Button>
            </div>
          </section>

          <section className="surface col-span-2 p-3.5">
            <SectionLabel>capture & behaviour</SectionLabel>
            <div className="grid grid-cols-2 gap-x-5 gap-y-2.5">
              <ToggleRow
                icon={<Cloud size={12} />}
                title="Cloud sync"
                hint="Mirror snippets, clips and activity to Supabase."
                checked={form.syncEnabled}
                onChange={(next) => update("syncEnabled", next)}
              />
              <ToggleRow
                icon={<Timer size={12} />}
                title="Activity tracker"
                hint="Sample the foreground app every 5 seconds."
                checked={form.trackerEnabled}
                onChange={(next) => update("trackerEnabled", next)}
              />
              <ToggleRow
                icon={<Database size={12} />}
                title="Clipboard capture"
                hint="Record text and images copied anywhere in Windows."
                checked={form.watchClipboard}
                onChange={(next) => update("watchClipboard", next)}
              />
              <ToggleRow
                icon={<Rocket size={12} />}
                title="Launch at login"
                hint="Start OmniDesk quietly in the system tray."
                checked={form.autostart}
                onChange={(next) => update("autostart", next)}
              />
            </div>

            <div className="mt-3 grid grid-cols-[1fr_110px_120px_120px] gap-2.5 border-t border-white/[0.055] pt-3">
              <label className="block">
                <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.12em] text-mist-500">
                  Device name
                </span>
                <input
                  className="field h-8 text-[11.5px]"
                  value={form.deviceName}
                  onChange={(event) => update("deviceName", event.target.value)}
                />
              </label>
              <label className="block">
                <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.12em] text-mist-500">
                  Hotkey
                </span>
                <input
                  className="field h-8 font-mono text-[11px]"
                  value={form.hotkey}
                  onChange={(event) => update("hotkey", event.target.value)}
                  spellCheck={false}
                />
              </label>
              <label className="block">
                <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.12em] text-mist-500">
                  Retention
                </span>
                <div className="relative">
                  <input
                    type="number"
                    min={1}
                    max={365}
                    className="field h-8 pr-7 text-[11px]"
                    value={form.retentionDays}
                    onChange={(event) =>
                      update("retentionDays", Number(event.target.value) || 30)
                    }
                  />
                  <span className="absolute right-2 top-1/2 -translate-y-1/2 font-mono text-[9px] text-mist-500">
                    d
                  </span>
                </div>
              </label>
              <label className="block">
                <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.12em] text-mist-500">
                  Upload cap
                </span>
                <div className="relative">
                  <input
                    type="number"
                    min={1}
                    max={100}
                    className="field h-8 pr-8 text-[11px]"
                    value={form.maxUploadMb}
                    onChange={(event) =>
                      update("maxUploadMb", Number(event.target.value) || 20)
                    }
                  />
                  <span className="absolute right-2 top-1/2 -translate-y-1/2 font-mono text-[9px] text-mist-500">
                    MB
                  </span>
                </div>
              </label>
            </div>
          </section>

          <section className="surface p-3.5">
            <SectionLabel>shortcuts</SectionLabel>
            <div className="space-y-1.5">
              {[
                ["Alt + Space", "Show / hide OmniDesk"],
                ["Ctrl + K", "Focus search"],
                ["Ctrl + 1 – 6", "Jump between tabs"],
                ["Esc", "Clear search / hide window"],
              ].map(([keys, action]) => (
                <div key={keys} className="flex items-center justify-between">
                  <span className="text-[10.5px] text-mist-400">{action}</span>
                  <span className="kbd">{keys}</span>
                </div>
              ))}
            </div>
            <p className="mt-2.5 flex items-start gap-1.5 border-t border-white/[0.055] pt-2 text-[9.5px] leading-relaxed text-mist-600">
              <Keyboard size={10} className="mt-0.5 shrink-0" />
              Hotkey changes apply immediately; if Windows refuses the combination it
              keeps the previous one.
            </p>
          </section>

          <section className="surface p-3.5">
            <SectionLabel>local data</SectionLabel>
            <div className="space-y-1.5 text-[10.5px] text-mist-400">
              <div className="flex items-center justify-between">
                <span>SQLite vault</span>
                <span className="font-mono text-[9px] text-mist-600">omnidesk.db</span>
              </div>
              <div className="flex items-center justify-between">
                <span>Session store</span>
                <span className="font-mono text-[9px] text-mist-600">DPAPI</span>
              </div>
              <div className="flex items-center justify-between">
                <span>App version</span>
                <span className="font-mono text-[9px] text-mist-600">v{version}</span>
              </div>
            </div>
            <Button className="mt-2.5 w-full" onClick={() => void api.openDataDir()}>
              <FolderOpen size={12} /> Open data folder
            </Button>
            <p className="mt-2 text-[9.5px] leading-relaxed text-mist-600">
              Offline-first: every write lands in SQLite before it is queued for
              Supabase, so nothing is lost when the network drops.
            </p>
          </section>
        </div>
      </div>
    </div>
  );
}

function ToggleRow({
  icon,
  title,
  hint,
  checked,
  onChange,
}: {
  icon: ReactNode;
  title: string;
  hint: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <div className="flex items-start gap-2">
      <span className="mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md border border-white/[0.07] bg-white/[0.03] text-mist-400">
        {icon}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-center justify-between gap-2">
          <span className="text-[11.5px] font-medium text-mist-200">{title}</span>
          <Toggle checked={checked} onChange={onChange} label={title} />
        </div>
        <p className="mt-0.5 text-[9.5px] leading-relaxed text-mist-600">{hint}</p>
      </div>
    </div>
  );
}
