import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActivityRow,
  AuthOutcome,
  AuthState,
  Bootstrap,
  ClipItem,
  NewSnippet,
  PomodoroState,
  ScreenshotResult,
  Settings,
  Snippet,
  SyncStatus,
  TrackerStatus,
  UploadResult,
} from "./types";

export const isTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isTauri) return tauriInvoke<T>(cmd, args);
  return demoInvoke<T>(cmd, args);
}

export function onEvent<T>(
  event: string,
  handler: (payload: T) => void,
): Promise<UnlistenFn> {
  if (!isTauri) return Promise.resolve(() => undefined);
  return tauriListen<T>(event, (e) => handler(e.payload));
}

export const api = {
  bootstrap: () => invoke<Bootstrap>("bootstrap"),
  listClips: (search: string) =>
    invoke<ClipItem[]>("clipboard_list", { search }),
  copyClipItem: (id: string) => invoke<void>("clipboard_copy_item", { id }),
  copyText: (text: string) => invoke<void>("clipboard_copy_text", { text }),
  deleteClip: (id: string) => invoke<void>("clipboard_delete", { id }),
  togglePin: (id: string) => invoke<boolean>("clipboard_pin", { id }),
  clearClips: (keepPinned: boolean) =>
    invoke<void>("clipboard_clear", { keepPinned }),
  setClipPaused: (paused: boolean) =>
    invoke<boolean>("clipboard_set_paused", { paused }),
  listSnippets: (search: string) =>
    invoke<Snippet[]>("snippet_list", { search }),
  createSnippet: (input: NewSnippet) =>
    invoke<Snippet>("snippet_create", { input }),
  updateSnippet: (id: string, input: NewSnippet) =>
    invoke<Snippet>("snippet_update", { id, input }),
  deleteSnippet: (id: string) => invoke<void>("snippet_delete", { id }),
  captureScreenshot: () => invoke<ScreenshotResult>("capture_screenshot"),
  uploadFile: (path: string, copyUrl = true) =>
    invoke<UploadResult>("upload_file", { path, copyUrl }),
  revealPath: (path: string) => invoke<void>("reveal_path", { path }),
  openDataDir: () => invoke<void>("open_data_dir"),
  trackerStatus: () => invoke<TrackerStatus>("tracker_status"),
  setTrackerPaused: (paused: boolean) =>
    invoke<boolean>("tracker_set_paused", { paused }),
  activityToday: () => invoke<ActivityRow[]>("activity_today"),
  pomodoroStart: (focusMinutes: number, breakMinutes: number) =>
    invoke<PomodoroState>("pomodoro_start", { focusMinutes, breakMinutes }),
  pomodoroToggle: () => invoke<PomodoroState>("pomodoro_toggle"),
  pomodoroReset: () => invoke<PomodoroState>("pomodoro_reset"),
  getSettings: () => invoke<Settings>("settings_get"),
  saveSettings: (settings: Settings) =>
    invoke<Settings>("settings_save", { settings }),
  signIn: (email: string, password: string) =>
    invoke<AuthState>("auth_sign_in", { email, password }),
  signUp: (email: string, password: string) =>
    invoke<AuthOutcome>("auth_sign_up", { email, password }),
  signOut: () => invoke<AuthState>("auth_sign_out"),
  authState: () => invoke<AuthState>("auth_state"),
  syncNow: () => invoke<SyncStatus>("sync_now"),
  hide: () => invoke<void>("app_hide"),
  show: () => invoke<void>("app_show"),
  setModalOpen: (open: boolean) => invoke<void>("set_modal_open", { open }),
};

// ---------------------------------------------------------------------------
// Browser-only preview store. `npm run dev` in a normal browser shows the full
// UI with seeded data; the packaged app always uses the Rust commands above.
// ---------------------------------------------------------------------------

const DEMO_KEY = "omnidesk.demo.v1";

interface DemoStore {
  clips: ClipItem[];
  snippets: Snippet[];
  settings: Settings;
  auth: AuthState;
  activity: ActivityRow[];
  pomodoro: PomodoroState;
  pausedClip: boolean;
  pausedTracker: boolean;
  uploads: UploadResult[];
}

const now = Date.now();
const iso = (minutesAgo: number) => new Date(now - minutesAgo * 60_000).toISOString();
const today = new Date().toISOString().slice(0, 10);

function seed(): DemoStore {
  return {
    settings: {
      supabaseUrl: "https://demo.supabase.co",
      anonKey: "demo-publishable-key",
      email: "you@omnidesk.app",
      deviceName: "DESKTOP-STUDIO",
      watchClipboard: true,
      syncEnabled: true,
      trackerEnabled: true,
      autostart: false,
      hotkey: "Alt+Space",
      retentionDays: 30,
      maxUploadMb: 20,
    },
    auth: {
      authenticated: true,
      email: "you@omnidesk.app",
      userId: "00000000-0000-4000-8000-000000000000",
      expiresAt: Math.floor(now / 1000) + 3600,
    },
    clips: [
      {
        id: "c1",
        kind: "text",
        content: "supabase functions deploy omni-sync --no-verify-jwt",
        sourceApp: "Windows Terminal",
        preview: null,
        createdAt: iso(2),
        pinned: true,
        synced: true,
      },
      {
        id: "c2",
        kind: "text",
        content:
          "The best interface is the one you can summon with a single keystroke — everything else is chrome.",
        sourceApp: "Notion",
        preview: null,
        createdAt: iso(11),
        pinned: false,
        synced: true,
      },
      {
        id: "c3",
        kind: "text",
        content: "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI... omnidesk@studio",
        sourceApp: "VS Code",
        preview: null,
        createdAt: iso(48),
        pinned: false,
        synced: true,
      },
      {
        id: "c4",
        kind: "text",
        content: "SELECT app_name, sum(duration_seconds) FROM activity_logs GROUP BY 1 ORDER BY 2 DESC;",
        sourceApp: "Supabase",
        preview: null,
        createdAt: iso(95),
        pinned: false,
        synced: false,
      },
      {
        id: "c5",
        kind: "text",
        content: "https://abscvemuyxhvumcpwavo.supabase.co/storage/v1/object/sign/omnidesk-uploads/...",
        sourceApp: "Google Chrome",
        preview: null,
        createdAt: iso(240),
        pinned: false,
        synced: true,
      },
    ],
    snippets: [
      {
        id: "s1",
        title: "Supabase RLS starter",
        content:
          "alter table public.notes enable row level security;\n\ncreate policy \"own rows\"\n  on public.notes for all\n  to authenticated\n  using ((select auth.uid()) = user_id)\n  with check ((select auth.uid()) = user_id);",
        category: "sql",
        isPinned: true,
        createdAt: iso(600),
        updatedAt: iso(120),
        dirty: false,
      },
      {
        id: "s2",
        title: "Tauri tray toggle",
        content:
          "let tray = TrayIconBuilder::with_id(\"main\")\n    .menu(&menu)\n    .show_menu_on_left_click(false)\n    .build(app)?;",
        category: "rust",
        isPinned: false,
        createdAt: iso(1500),
        updatedAt: iso(700),
        dirty: false,
      },
      {
        id: "s3",
        title: "Standup template",
        content:
          "Yesterday:\n- \n\nToday:\n- \n\nBlockers:\n- none",
        category: "work",
        isPinned: false,
        createdAt: iso(3000),
        updatedAt: iso(2900),
        dirty: true,
      },
    ],
    activity: [
      { appName: "VS Code", durationSeconds: 7840, loggedDate: today },
      { appName: "Google Chrome", durationSeconds: 5120, loggedDate: today },
      { appName: "Windows Terminal", durationSeconds: 3260, loggedDate: today },
      { appName: "Figma", durationSeconds: 1980, loggedDate: today },
      { appName: "Slack", durationSeconds: 940, loggedDate: today },
    ],
    pomodoro: {
      phase: "idle",
      remainingSecs: 25 * 60,
      running: false,
      sessionsToday: 3,
      focusMinutes: 25,
      breakMinutes: 5,
      totalSecs: 25 * 60,
    },
    pausedClip: false,
    pausedTracker: false,
    uploads: [],
  };
}

function loadDemo(): DemoStore {
  try {
    const raw = localStorage.getItem(DEMO_KEY);
    if (raw) return { ...seed(), ...(JSON.parse(raw) as DemoStore) };
  } catch {
    /* ignore corrupted preview state */
  }
  const fresh = seed();
  saveDemo(fresh);
  return fresh;
}

function saveDemo(store: DemoStore) {
  try {
    localStorage.setItem(DEMO_KEY, JSON.stringify(store));
  } catch {
    /* ignore quota errors in preview mode */
  }
}

function demoBootstrap(store: DemoStore): Bootstrap {
  return {
    settings: store.settings,
    auth: store.auth,
    stats: {
      clips: store.clips.length,
      snippets: store.snippets.length,
      pending: 2,
    },
    sync: {
      online: true,
      pending: 2,
      lastSync: iso(1),
      lastError: null,
    },
    tracker: {
      tracking: store.settings.trackerEnabled,
      paused: store.pausedTracker,
      currentApp: "VS Code",
      today: store.activity,
      pomodoro: store.pomodoro,
    },
    appVersion: "0.1.0",
  };
}

function demoCanvasShot(): ScreenshotResult {
  const canvas = document.createElement("canvas");
  canvas.width = 1440;
  canvas.height = 810;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const gradient = ctx.createLinearGradient(0, 0, 1440, 810);
    gradient.addColorStop(0, "#0c0d10");
    gradient.addColorStop(1, "#171a20");
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, 1440, 810);
    ctx.strokeStyle = "rgba(216,243,107,0.18)";
    ctx.lineWidth = 2;
    for (let x = 0; x < 1440; x += 80) {
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, 810);
      ctx.stroke();
    }
    for (let y = 0; y < 810; y += 80) {
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(1440, y);
      ctx.stroke();
    }
    ctx.fillStyle = "#d8f36b";
    ctx.font = "600 22px 'Segoe UI', sans-serif";
    ctx.fillText("OMNIDESK PREVIEW CAPTURE", 120, 180);
    ctx.fillStyle = "#f4f5f7";
    ctx.font = "600 64px 'Segoe UI', sans-serif";
    ctx.fillText("Everything, one keystroke away.", 120, 300);
    ctx.fillStyle = "#b3b8c4";
    ctx.font = "400 26px 'Segoe UI', sans-serif";
    ctx.fillText("Screen captured locally · OCR extracted on-device", 120, 360);
    ctx.fillStyle = "#d8f36b";
    ctx.font = "500 22px Consolas, monospace";
    ctx.fillText("Alt + Space  →  OmniDesk", 120, 470);
  }
  return {
    path: "C:\\Users\\You\\AppData\\Roaming\\OmniDesk\\screenshots\\omnidesk-preview.png",
    width: 1440,
    height: 810,
    previewDataUrl: canvas.toDataURL("image/png"),
    ocrText:
      "OMNIDESK PREVIEW CAPTURE\n\nEverything, one keystroke away.\n\nScreen captured locally · OCR extracted on-device\n\nAlt + Space → OmniDesk",
    ocrOk: true,
    ocrError: null,
  };
}

async function demoInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const store = loadDemo();
  const commit = (value: T): T => {
    saveDemo(store);
    return value;
  };

  switch (cmd) {
    case "bootstrap":
      return demoBootstrap(store) as T;
    case "clipboard_list": {
      const search = String(args?.search ?? "").toLowerCase();
      const clips = store.clips.filter(
        (clip) => !search || clip.content.toLowerCase().includes(search),
      );
      return clips as T;
    }
    case "clipboard_pin": {
      const clip = store.clips.find((c) => c.id === args?.id);
      if (clip) clip.pinned = !clip.pinned;
      return commit(Boolean(clip?.pinned) as unknown as T) as T;
    }
    case "clipboard_delete":
      store.clips = store.clips.filter((c) => c.id !== args?.id);
      return commit(undefined as T);
    case "clipboard_clear": {
      const keepPinned = Boolean(args?.keepPinned);
      store.clips = keepPinned ? store.clips.filter((c) => c.pinned) : [];
      return commit(undefined as T);
    }
    case "clipboard_set_paused":
      store.pausedClip = Boolean(args?.paused);
      return commit(store.pausedClip as unknown as T);
    case "snippet_list": {
      const search = String(args?.search ?? "").toLowerCase();
      const snippets = store.snippets.filter(
        (s) =>
          !search ||
          `${s.title} ${s.content} ${s.category}`.toLowerCase().includes(search),
      );
      return snippets as T;
    }
    case "snippet_create": {
      const input = args?.input as NewSnippet;
      const snippet: Snippet = {
        id: `s${Date.now()}`,
        ...input,
        createdAt: new Date().toISOString(),
        updatedAt: new Date().toISOString(),
        dirty: true,
      };
      store.snippets.unshift(snippet);
      return commit(snippet as T);
    }
    case "snippet_update": {
      const input = args?.input as NewSnippet;
      const snippet = store.snippets.find((s) => s.id === args?.id);
      if (snippet) {
        Object.assign(snippet, input, { updatedAt: new Date().toISOString(), dirty: true });
      }
      return commit(snippet as T);
    }
    case "snippet_delete":
      store.snippets = store.snippets.filter((s) => s.id !== args?.id);
      return commit(undefined as T);
    case "capture_screenshot":
      return demoCanvasShot() as T;
    case "upload_file": {
      const path = String(args?.path ?? "file.bin");
      const name = path.split(/[\\/]/).pop() ?? "file.bin";
      const upload: UploadResult = {
        path: `demo-user/${Date.now()}-${name}`,
        signedUrl: `https://abscvemuyxhvumcpwavo.supabase.co/storage/v1/object/sign/omnidesk-uploads/demo/${name}?token=preview`,
        bytes: 128_000,
      };
      store.uploads.unshift(upload);
      return commit(upload as T);
    }
    case "tracker_status":
      return {
        tracking: store.settings.trackerEnabled,
        paused: store.pausedTracker,
        currentApp: "VS Code",
        today: store.activity,
        pomodoro: store.pomodoro,
      } as T;
    case "tracker_set_paused":
      store.pausedTracker = Boolean(args?.paused);
      return commit(store.pausedTracker as unknown as T);
    case "activity_today":
      return store.activity as T;
    case "pomodoro_start": {
      const focus = Number(args?.focusMinutes ?? 25);
      const brk = Number(args?.breakMinutes ?? 5);
      store.pomodoro = {
        ...store.pomodoro,
        phase: "focus",
        focusMinutes: focus,
        breakMinutes: brk,
        remainingSecs: focus * 60,
        totalSecs: focus * 60,
        running: true,
      };
      return commit(store.pomodoro as T);
    }
    case "pomodoro_toggle":
      store.pomodoro.running = !store.pomodoro.running;
      if (store.pomodoro.phase === "idle") store.pomodoro.phase = "focus";
      return commit(store.pomodoro as T);
    case "pomodoro_reset":
      store.pomodoro = {
        ...store.pomodoro,
        phase: "idle",
        running: false,
        remainingSecs: store.pomodoro.focusMinutes * 60,
        totalSecs: store.pomodoro.focusMinutes * 60,
      };
      return commit(store.pomodoro as T);
    case "settings_get":
      return store.settings as T;
    case "settings_save":
      store.settings = args?.settings as Settings;
      return commit(store.settings as T);
    case "auth_sign_in": {
      const email = String(args?.email ?? "");
      store.auth = {
        authenticated: true,
        email,
        userId: "00000000-0000-4000-8000-000000000000",
        expiresAt: Math.floor(Date.now() / 1000) + 3600,
      };
      return commit(store.auth as T);
    }
    case "auth_sign_up":
      return {
        auth: store.auth,
        needsConfirmation: false,
      } as T;
    case "auth_sign_out":
      store.auth = {
        authenticated: false,
        email: null,
        userId: null,
        expiresAt: null,
      };
      return commit(store.auth as T);
    case "auth_state":
      return store.auth as T;
    case "sync_now":
      return {
        online: true,
        pending: 0,
        lastSync: new Date().toISOString(),
        lastError: null,
      } as T;
    default:
      return undefined as T;
  }
}
