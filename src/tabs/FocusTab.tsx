import { useEffect, useState } from "react";
import {
  Activity,
  Coffee,
  Pause,
  Play,
  RotateCcw,
  Timer,
  Zap,
} from "lucide-react";
import clsx from "clsx";
import { api } from "../lib/api";
import { formatClock, formatDuration } from "../lib/format";
import type { ActivityRow, PomodoroState, TrackerStatus } from "../lib/types";
import { Button, Spinner } from "../components/ui";

const presets = [
  { focus: 25, break: 5, label: "25 / 5" },
  { focus: 50, break: 10, label: "50 / 10" },
  { focus: 90, break: 20, label: "90 / 20" },
];

export function FocusTab({
  tracker,
  pomodoro,
  onPomodoro,
  onTracker,
  onToast,
}: {
  tracker: TrackerStatus | null;
  pomodoro: PomodoroState | null;
  onPomodoro: (state: PomodoroState) => void;
  onTracker: (status: TrackerStatus) => void;
  onToast: (message: string, tone?: "default" | "success" | "danger") => void;
}) {
  const [today, setToday] = useState<ActivityRow[]>(tracker?.today ?? []);
  const [currentApp, setCurrentApp] = useState(tracker?.currentApp ?? null);
  const [paused, setPaused] = useState(tracker?.paused ?? false);
  const [loading, setLoading] = useState(!tracker);
  const [preset, setPreset] = useState({
    focus: pomodoro?.focusMinutes ?? 25,
    break: pomodoro?.breakMinutes ?? 5,
  });
  const [working, setWorking] = useState(false);

  useEffect(() => {
    let cancelled = false;

    const refresh = async () => {
      try {
        const status = await api.trackerStatus();
        if (cancelled) return;
        setToday(status.today);
        setCurrentApp(status.currentApp);
        setPaused(status.paused);
        onTracker(status);
      } catch {
        /* transient failures are fine; next tick retries */
      } finally {
        if (!cancelled) setLoading(false);
      }
    };

    void refresh();
    const interval = window.setInterval(() => void refresh(), 15_000);
    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [onTracker]);

  const total = today.reduce((sum, row) => sum + row.durationSeconds, 0);
  const max = Math.max(1, ...today.map((row) => row.durationSeconds));

  const isIdle = !pomodoro || pomodoro.phase === "idle";
  const totalSecs = isIdle ? preset.focus * 60 : pomodoro.totalSecs || preset.focus * 60;
  const remainingSecs = isIdle
    ? preset.focus * 60
    : pomodoro.remainingSecs;
  const progress = Math.min(1, Math.max(0, 1 - remainingSecs / Math.max(1, totalSecs)));
  const isBreak = pomodoro?.phase === "break";
  const running = Boolean(pomodoro?.running);

  const circumference = 2 * Math.PI * 76;

  const startOrPause = async () => {
    setWorking(true);
    try {
      if (isIdle) {
        const next = await api.pomodoroStart(preset.focus, preset.break);
        onPomodoro(next);
        onToast(`Focus session started · ${preset.focus} minutes`, "success");
      } else {
        const next = await api.pomodoroToggle();
        onPomodoro(next);
        onToast(next.running ? "Timer resumed" : "Timer paused");
      }
    } catch (error) {
      onToast(String(error), "danger");
    } finally {
      setWorking(false);
    }
  };

  const reset = async () => {
    try {
      const next = await api.pomodoroReset();
      onPomodoro(next);
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const toggleTracker = async () => {
    try {
      const next = await api.setTrackerPaused(!paused);
      setPaused(next);
      onToast(next ? "Activity tracking paused" : "Activity tracking resumed");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const phaseLabel = isIdle ? "ready" : isBreak ? "break" : "deep focus";
  const sessions = pomodoro?.sessionsToday ?? 0;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-start justify-between px-4 pb-2.5 pt-3.5">
        <div>
          <h1 className="text-[17px] font-semibold tracking-[-0.01em] text-mist-100">
            Focus & activity
          </h1>
          <p className="mt-0.5 text-[11px] text-mist-500">
            Pomodoro sessions and the apps that actually got your time today.
          </p>
        </div>
        <Button onClick={() => void toggleTracker()}>
          {paused ? <Play size={12} /> : <Pause size={12} />}
          {paused ? "Resume tracking" : "Pause tracking"}
        </Button>
      </div>

      <div className="flex min-h-0 flex-1 gap-3 px-4 pb-3">
        <div className="surface flex w-[292px] shrink-0 flex-col items-center px-4 pb-3 pt-2.5">
          <div className="flex w-full items-center justify-between font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
            <span className="flex items-center gap-1">
              <Timer size={10} /> pomodoro
            </span>
            <span
              className={clsx(
                "flex items-center gap-1 rounded-full border px-1.5 py-0.5",
                isBreak
                  ? "border-signal-info/25 text-signal-info"
                  : running
                    ? "border-citrus-400/25 text-citrus-300"
                    : "border-white/[0.07] text-mist-500",
              )}
            >
              {isBreak ? <Coffee size={8} /> : <Zap size={8} />}
              {phaseLabel}
            </span>
          </div>

          <div className="relative my-1.5 flex h-[182px] w-[182px] items-center justify-center">
            <svg viewBox="0 0 180 180" className="absolute inset-0 -rotate-90">
              <circle
                cx="90"
                cy="90"
                r="76"
                fill="none"
                stroke="rgba(255,255,255,0.055)"
                strokeWidth="6"
              />
              <circle
                cx="90"
                cy="90"
                r="76"
                fill="none"
                stroke={isBreak ? "#8DA6FF" : "#D8F36B"}
                strokeWidth="6"
                strokeLinecap="round"
                strokeDasharray={circumference}
                strokeDashoffset={circumference * (1 - progress)}
                className="transition-[stroke-dashoffset] duration-700 ease-linear"
                style={{
                  filter: `drop-shadow(0 0 6px ${
                    isBreak ? "rgba(141,166,255,0.35)" : "rgba(216,243,107,0.3)"
                  })`,
                }}
              />
            </svg>
            <div className="relative flex flex-col items-center">
              <span className="font-mono text-[36px] font-medium leading-none tracking-[-0.02em] text-mist-100">
                {formatClock(remainingSecs)}
              </span>
              <span className="mt-2 font-mono text-[8.5px] uppercase tracking-[0.2em] text-mist-500">
                {isIdle ? `${preset.focus} minute session` : isBreak ? "breathe" : "stay in it"}
              </span>
            </div>
          </div>

          <div className="flex w-full items-center justify-center gap-1">
            {presets.map((item) => (
              <button
                key={item.label}
                type="button"
                disabled={!isIdle}
                onClick={() => setPreset({ focus: item.focus, break: item.break })}
                className={clsx(
                  "rounded-md border px-2 py-1 font-mono text-[9.5px] transition disabled:opacity-40",
                  preset.focus === item.focus
                    ? "border-citrus-400/25 bg-citrus-400/[0.08] text-citrus-300"
                    : "border-white/[0.07] text-mist-500 hover:text-mist-300",
                )}
              >
                {item.label}
              </button>
            ))}
          </div>

          <div className="mt-2.5 flex items-center gap-1.5">
            <Button variant="primary" className="px-4" onClick={() => void startOrPause()} disabled={working}>
              {working ? (
                <Spinner />
              ) : running ? (
                <Pause size={12} />
              ) : (
                <Play size={12} />
              )}
              {running ? "Pause" : isIdle ? "Start focus" : "Resume"}
            </Button>
            <Button variant="ghost" onClick={() => void reset()} disabled={isIdle}>
              <RotateCcw size={12} /> Reset
            </Button>
          </div>

          <div className="mt-auto flex w-full items-center justify-between border-t border-white/[0.055] pt-2 font-mono text-[9px] uppercase tracking-[0.1em] text-mist-500">
            <span>{sessions} sessions today</span>
            <span className="text-mist-600">{preset.break}m break</span>
          </div>
        </div>

        <div className="flex min-w-0 flex-1 flex-col gap-3">
          <div className="surface flex flex-1 flex-col overflow-hidden">
            <div className="flex shrink-0 items-center justify-between border-b border-white/[0.055] px-3 py-2">
              <div className="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
                <Activity size={10} /> today
                <span className="text-mist-600">·</span>
                <span className="normal-case tracking-normal text-mist-300">
                  {formatDuration(total)}
                </span>
              </div>
              <div className="flex items-center gap-1.5">
                <span
                  className={clsx(
                    "h-1.5 w-1.5 rounded-full",
                    paused ? "bg-mist-500" : "bg-signal-ok",
                  )}
                />
                <span className="max-w-[120px] truncate font-mono text-[9px] text-mist-500">
                  {paused ? "paused" : currentApp ?? "idle"}
                </span>
              </div>
            </div>

            <div className="scroll-area min-h-0 flex-1 overflow-y-auto p-2">
              {loading ? (
                <div className="flex items-center justify-center gap-2 py-10 font-mono text-[10px] uppercase tracking-[0.16em] text-mist-500">
                  <Spinner /> reading activity
                </div>
              ) : today.length === 0 ? (
                <div className="flex flex-col items-center justify-center gap-2 py-10 text-center">
                  <Activity size={16} className="text-mist-500" />
                  <p className="text-[11px] text-mist-400">No activity recorded yet</p>
                  <p className="max-w-[220px] text-[10px] leading-relaxed text-mist-600">
                    Keep OmniDesk in the tray. It samples the foreground window every
                    five seconds and only counts active time.
                  </p>
                </div>
              ) : (
                today.map((row, index) => (
                  <div
                    key={`${row.appName}-${row.loggedDate}`}
                    className="mb-1 flex items-center gap-2 rounded-md px-1.5 py-1.5 transition hover:bg-white/[0.025]"
                  >
                    <span
                      className={clsx(
                        "flex h-6 w-6 shrink-0 items-center justify-center rounded-md border font-mono text-[9px]",
                        index === 0
                          ? "border-citrus-400/25 bg-citrus-400/[0.08] text-citrus-300"
                          : "border-white/[0.07] bg-white/[0.03] text-mist-400",
                      )}
                    >
                      {row.appName.slice(0, 1).toUpperCase()}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="truncate text-[11.5px] text-mist-200">
                          {row.appName}
                        </span>
                        <span className="shrink-0 font-mono text-[9.5px] text-mist-500">
                          {formatDuration(row.durationSeconds)}
                        </span>
                      </div>
                      <div className="mt-1 h-[3px] overflow-hidden rounded-full bg-white/[0.05]">
                        <div
                          className={clsx(
                            "h-full rounded-full",
                            index === 0 ? "bg-citrus-400/70" : "bg-white/20",
                          )}
                          style={{
                            width: `${Math.max(3, (row.durationSeconds / max) * 100)}%`,
                          }}
                        />
                      </div>
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>

          <div className="flex shrink-0 items-center justify-between rounded-lg border border-white/[0.055] bg-white/[0.015] px-3 py-2">
            <p className="max-w-[340px] text-[10px] leading-relaxed text-mist-500">
              Daily totals are merged into <span className="font-mono text-mist-400">activity_logs</span>{" "}
              and synced once a minute — never keystrokes or window contents.
            </p>
            <span className="font-mono text-[9px] uppercase tracking-[0.1em] text-mist-600">
              private
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
