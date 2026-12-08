export type TabId = "clipboard" | "snippets" | "screenshot" | "focus" | "files" | "settings";

export interface ClipItem {
  id: string;
  content: string;
  kind: "text" | "image";
  sourceApp: string | null;
  preview: string | null;
  createdAt: string;
  pinned: boolean;
  synced: boolean;
}

export interface Snippet {
  id: string;
  title: string;
  content: string;
  category: string;
  isPinned: boolean;
  createdAt: string;
  updatedAt: string;
  dirty: boolean;
}

export interface NewSnippet {
  title: string;
  content: string;
  category: string;
  isPinned: boolean;
}

export interface ActivityRow {
  appName: string;
  durationSeconds: number;
  loggedDate: string;
}

export interface SyncStatus {
  online: boolean;
  pending: number;
  lastSync: string | null;
  lastError: string | null;
}

export interface AuthState {
  authenticated: boolean;
  email: string | null;
  userId: string | null;
  expiresAt: number | null;
}

export interface Settings {
  supabaseUrl: string;
  anonKey: string;
  email: string;
  deviceName: string;
  watchClipboard: boolean;
  syncEnabled: boolean;
  trackerEnabled: boolean;
  autostart: boolean;
  hotkey: string;
  retentionDays: number;
  maxUploadMb: number;
}

export interface PomodoroState {
  phase: "idle" | "focus" | "break";
  remainingSecs: number;
  running: boolean;
  sessionsToday: number;
  focusMinutes: number;
  breakMinutes: number;
  totalSecs: number;
}

export interface TrackerStatus {
  tracking: boolean;
  paused: boolean;
  currentApp: string | null;
  today: ActivityRow[];
  pomodoro: PomodoroState;
}

export interface TrackerTick {
  currentApp: string | null;
  paused: boolean;
  todaySeconds: number;
}

export interface Stats {
  clips: number;
  snippets: number;
  pending: number;
}

export interface Bootstrap {
  settings: Settings;
  auth: AuthState;
  stats: Stats;
  sync: SyncStatus;
  tracker: TrackerStatus;
  appVersion: string;
}

export interface ScreenshotResult {
  path: string;
  width: number;
  height: number;
  previewDataUrl: string;
  ocrText: string;
  ocrOk: boolean;
  ocrError: string | null;
}

export interface UploadResult {
  path: string;
  signedUrl: string;
  bytes: number;
}

export interface AuthOutcome {
  auth: AuthState;
  needsConfirmation: boolean;
}

export interface ToastMessage {
  id: number;
  message: string;
  tone: "default" | "success" | "danger";
}
