import { useCallback, useEffect, useRef, useState } from "react";
import { api, isTauri, onEvent } from "./lib/api";
import type {
  AuthState,
  Bootstrap,
  PomodoroState,
  Settings,
  Stats,
  SyncStatus,
  TabId,
  ToastMessage,
  TrackerStatus,
} from "./lib/types";
import { Sidebar } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { TopBar } from "./components/TopBar";
import { ClipboardTab } from "./tabs/ClipboardTab";
import { SnippetsTab } from "./tabs/SnippetsTab";
import { ScreenshotTab } from "./tabs/ScreenshotTab";
import { FocusTab } from "./tabs/FocusTab";
import { FilesTab } from "./tabs/FilesTab";
import { SettingsTab } from "./tabs/SettingsTab";
import { Logo, Spinner } from "./components/ui";

export default function App() {
  const [loaded, setLoaded] = useState(false);
  const [booting, setBooting] = useState(true);
  const [bootError, setBootError] = useState<string | null>(null);

  const [tab, setTab] = useState<TabId>("clipboard");
  const [search, setSearch] = useState("");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [auth, setAuth] = useState<AuthState | null>(null);
  const [sync, setSync] = useState<SyncStatus>({
    online: false,
    pending: 0,
    lastSync: null,
    lastError: null,
  });
  const [stats, setStats] = useState<Stats>({ clips: 0, snippets: 0, pending: 0 });
  const [tracker, setTracker] = useState<TrackerStatus | null>(null);
  const [pomodoro, setPomodoro] = useState<PomodoroState | null>(null);
  const [version, setVersion] = useState("0.1.0");

  const [clipRevision, setClipRevision] = useState(0);
  const [snippetRevision, setSnippetRevision] = useState(0);

  const [toasts, setToasts] = useState<ToastMessage[]>([]);
  const toastId = useRef(0);
  const searchRef = useRef<HTMLInputElement>(null);

  const pushToast = useCallback(
    (message: string, tone: ToastMessage["tone"] = "default") => {
      const id = ++toastId.current;
      setToasts((current) => [...current.slice(-2), { id, message, tone }]);
      window.setTimeout(() => {
        setToasts((current) => current.filter((toast) => toast.id !== id));
      }, 2800);
    },
    [],
  );

  const applyBootstrap = useCallback((data: Bootstrap) => {
    setSettings(data.settings);
    setAuth(data.auth);
    setSync(data.sync);
    setStats(data.stats);
    setTracker(data.tracker);
    setPomodoro(data.tracker.pomodoro);
    setVersion(data.appVersion);
  }, []);

  const load = useCallback(
    async (quiet = false) => {
      try {
        const data = await api.bootstrap();
        applyBootstrap(data);
        setBootError(null);
      } catch (error) {
        if (!quiet) setBootError(String(error));
      } finally {
        setLoaded(true);
        setBooting(false);
      }
    },
    [applyBootstrap],
  );

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    const cleanups: Array<() => void> = [];
    const register = async () => {
      cleanups.push(
        await onEvent<unknown>("clipboard://new", () => {
          setClipRevision((value) => value + 1);
          void load(true);
        }),
      );
      cleanups.push(
        await onEvent<unknown>("clipboard://changed", () => {
          setClipRevision((value) => value + 1);
          void load(true);
        }),
      );
      cleanups.push(
        await onEvent<boolean>("clipboard://paused", (paused) => {
          pushToast(paused ? "Clipboard capture paused" : "Clipboard capture resumed");
        }),
      );
      cleanups.push(
        await onEvent<unknown>("snippets://changed", () => {
          setSnippetRevision((value) => value + 1);
          void load(true);
        }),
      );
      cleanups.push(
        await onEvent<SyncStatus>("sync://status", (status) => {
          setSync(status);
          setStats((current) => ({ ...current, pending: status.pending }));
        }),
      );
      cleanups.push(
        await onEvent<TrackerStatus>("tracker://changed", () => {
          void api.trackerStatus().then((next) => {
            setTracker(next);
            setPomodoro(next.pomodoro);
          });
        }),
      );
      cleanups.push(
        await onEvent<boolean>("tracker://paused", (paused) => {
          pushToast(paused ? "Activity tracking paused" : "Activity tracking resumed");
        }),
      );
      cleanups.push(
        await onEvent<PomodoroState>("pomodoro://tick", (state) => {
          setPomodoro(state);
        }),
      );
      cleanups.push(
        await onEvent<{ phase: string }>("pomodoro://complete", ({ phase }) => {
          if (phase === "focus") {
            pushToast("Focus session complete — take a breath.", "success");
          } else {
            pushToast("Break over — back to deep work.", "success");
          }
          beep();
        }),
      );
      cleanups.push(
        await onEvent<string>("app://toast", (message) => pushToast(message)),
      );
      cleanups.push(
        await onEvent<Settings>("settings://changed", (next) => setSettings(next)),
      );
      cleanups.push(
        await onEvent<unknown>("launcher://opened", () => {
          searchRef.current?.focus();
          setClipRevision((value) => value + 1);
          setSnippetRevision((value) => value + 1);
          void load(true);
        }),
      );
    };
    void register();

    return () => {
      cleanups.forEach((cleanup) => cleanup());
    };
  }, [load, pushToast]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const meta = event.ctrlKey || event.metaKey;
      if (meta && event.key.toLowerCase() === "k") {
        event.preventDefault();
        searchRef.current?.focus();
        return;
      }
      if (meta && /^[1-6]$/.test(event.key)) {
        event.preventDefault();
        const order: TabId[] = [
          "clipboard",
          "snippets",
          "screenshot",
          "focus",
          "files",
          "settings",
        ];
        const next = order[Number(event.key) - 1];
        if (next) {
          setTab(next);
          setSearch("");
        }
        return;
      }
      if (event.key === "Escape") {
        if (document.querySelector("[data-modal-open='true']")) return;
        if (search) {
          setSearch("");
          return;
        }
        void api.hide();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [search]);

  useEffect(() => {
    if (isTauri) searchRef.current?.focus();
  }, [loaded]);

  if (booting && !loaded) {
    return (
      <div className="shell items-center justify-center">
        <div className="flex flex-col items-center gap-4">
          <Logo size={46} />
          <div className="flex items-center gap-2 font-mono text-[11px] uppercase tracking-[0.18em] text-mist-500">
            <Spinner /> initializing local store
          </div>
        </div>
      </div>
    );
  }

  if (bootError) {
    return (
      <div className="shell items-center justify-center p-10">
        <div className="surface max-w-[420px] p-5 text-center">
          <p className="text-[13px] font-medium text-mist-100">
            OmniDesk could not start
          </p>
          <p className="mt-2 break-words font-mono text-[11px] leading-relaxed text-signal-danger/90">
            {bootError}
          </p>
          <button
            type="button"
            className="btn btn-primary mt-4"
            onClick={() => {
              setBootError(null);
              setBooting(true);
              void load();
            }}
          >
            Try again
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="shell">
      <TopBar
        tab={tab}
        search={search}
        onSearch={setSearch}
        searchRef={searchRef}
        sync={sync}
        auth={auth}
        onHide={() => void api.hide()}
      />

      <div className="relative flex min-h-0 flex-1">
        <Sidebar
          active={tab}
          onChange={(next) => {
            setTab(next);
            setSearch("");
          }}
          stats={stats}
          pending={sync.pending}
        />

        <main className="relative flex min-w-0 flex-1 flex-col">
          <div key={tab} className="flex min-h-0 flex-1 animate-fade-up flex-col">
            {tab === "clipboard" && (
              <ClipboardTab
                search={search}
                revision={clipRevision}
                onChanged={() => void load(true)}
                onToast={pushToast}
              />
            )}
            {tab === "snippets" && (
              <SnippetsTab
                search={search}
                revision={snippetRevision}
                onChanged={() => {
                  setSnippetRevision((value) => value + 1);
                  void load(true);
                }}
                onToast={pushToast}
              />
            )}
            {tab === "screenshot" && <ScreenshotTab onToast={pushToast} />}
            {tab === "focus" && (
              <FocusTab
                tracker={tracker}
                pomodoro={pomodoro}
                onPomodoro={setPomodoro}
                onTracker={setTracker}
                onToast={pushToast}
              />
            )}
            {tab === "files" && <FilesTab onToast={pushToast} />}
            {tab === "settings" && settings && auth && (
              <SettingsTab
                settings={settings}
                auth={auth}
                sync={sync}
                version={version}
                onSaved={(next) => {
                  setSettings(next);
                  void load(true);
                }}
                onAuth={(next) => {
                  setAuth(next);
                  setSnippetRevision((value) => value + 1);
                  void load(true);
                }}
                onToast={pushToast}
              />
            )}
          </div>

          <div className="pointer-events-none absolute bottom-3 right-3 z-50 flex w-[300px] flex-col gap-2">
            {toasts.map((toast) => (
              <div
                key={toast.id}
                className={`animate-toast pointer-events-auto rounded-lg border px-3 py-2 text-[12px] shadow-panel backdrop-blur ${
                  toast.tone === "success"
                    ? "border-signal-ok/25 bg-signal-ok/[0.08] text-signal-ok"
                    : toast.tone === "danger"
                      ? "border-signal-danger/25 bg-signal-danger/[0.08] text-signal-danger"
                      : "border-white/[0.1] bg-ink-800/95 text-mist-200"
                }`}
              >
                {toast.message}
              </div>
            ))}
          </div>
        </main>
      </div>

      <StatusBar
        sync={sync}
        auth={auth}
        settings={settings}
        version={version}
        preview={!isTauri}
      />
    </div>
  );
}

function beep() {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext })
        .webkitAudioContext;
    const context = new AudioCtx();
    const oscillator = context.createOscillator();
    const gain = context.createGain();
    oscillator.type = "sine";
    oscillator.frequency.value = 660;
    gain.gain.value = 0.06;
    oscillator.connect(gain);
    gain.connect(context.destination);
    oscillator.start();
    oscillator.stop(context.currentTime + 0.18);
    window.setTimeout(() => void context.close(), 500);
  } catch {
    /* audio is a nice-to-have */
  }
}
