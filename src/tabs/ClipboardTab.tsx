import { useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Clipboard as ClipboardIcon,
  Copy,
  Image as ImageIcon,
  Pause,
  Pin,
  PinOff,
  Play,
  SearchX,
  Trash2,
} from "lucide-react";
import clsx from "clsx";
import { api, onEvent } from "../lib/api";
import { dayLabel, relativeTime } from "../lib/format";
import type { ClipItem } from "../lib/types";
import { Button, EmptyState, Spinner } from "../components/ui";
import { Modal } from "../components/Modal";

type Filter = "all" | "text" | "images" | "pinned";

const filters: Array<{ id: Filter; label: string }> = [
  { id: "all", label: "All" },
  { id: "text", label: "Text" },
  { id: "images", label: "Images" },
  { id: "pinned", label: "Pinned" },
];

export function ClipboardTab({
  search,
  revision,
  onChanged,
  onToast,
}: {
  search: string;
  revision: number;
  onChanged: () => void;
  onToast: (message: string, tone?: "default" | "success" | "danger") => void;
}) {
  const [clips, setClips] = useState<ClipItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [filter, setFilter] = useState<Filter>("all");
  const [paused, setPaused] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const [clearing, setClearing] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      try {
        const list = await api.listClips(search);
        if (!cancelled) setClips(list);
      } catch (error) {
        if (!cancelled) onToast(String(error), "danger");
      } finally {
        if (!cancelled) setLoading(false);
      }
    }, 120);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [search, revision, onToast]);

  useEffect(() => {
    const unlisten = onEvent<boolean>("clipboard://paused", (next) => setPaused(next));
    return () => void unlisten.then((fn) => fn());
  }, []);

  const filtered = useMemo(() => {
    return clips.filter((clip) => {
      if (filter === "pinned") return clip.pinned;
      if (filter === "text") return clip.kind === "text";
      if (filter === "images") return clip.kind === "image";
      return true;
    });
  }, [clips, filter]);

  const pinned = filtered.filter((clip) => clip.pinned);
  const rest = filtered.filter((clip) => !clip.pinned);
  const groups = useMemo(() => {
    const map = new Map<string, ClipItem[]>();
    for (const clip of rest) {
      const label = dayLabel(clip.createdAt);
      const bucket = map.get(label) ?? [];
      bucket.push(clip);
      map.set(label, bucket);
    }
    return Array.from(map.entries());
  }, [rest]);

  const copy = async (clip: ClipItem) => {
    try {
      await api.copyClipItem(clip.id);
      onToast("Copied to clipboard", "success");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const togglePin = async (clip: ClipItem) => {
    try {
      const pinnedNow = await api.togglePin(clip.id);
      setClips((current) =>
        current.map((item) =>
          item.id === clip.id ? { ...item, pinned: pinnedNow } : item,
        ),
      );
      onToast(pinnedNow ? "Pinned to the top" : "Unpinned");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const remove = async (clip: ClipItem) => {
    try {
      await api.deleteClip(clip.id);
      setClips((current) => current.filter((item) => item.id !== clip.id));
      onChanged();
      onToast("Clip removed");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const togglePause = async () => {
    try {
      const next = await api.setClipPaused(!paused);
      setPaused(next);
      onToast(next ? "Clipboard capture paused" : "Clipboard capture resumed");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const clearAll = async (keepPinned: boolean) => {
    setClearing(true);
    try {
      await api.clearClips(keepPinned);
      setClips((current) => (keepPinned ? current.filter((c) => c.pinned) : []));
      setConfirmClear(false);
      onChanged();
      onToast(keepPinned ? "Cleared unpinned clips" : "History cleared");
    } catch (error) {
      onToast(String(error), "danger");
    } finally {
      setClearing(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="shrink-0 px-4 pb-2.5 pt-3.5">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h1 className="text-[17px] font-semibold tracking-[-0.01em] text-mist-100">
              Clipboard
            </h1>
            <p className="mt-0.5 text-[11px] text-mist-500">
              Captured locally first — mirrored to the cloud when you are online.
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            <Button onClick={togglePause} title="Toggle clipboard capture">
              {paused ? <Play size={12} /> : <Pause size={12} />}
              {paused ? "Resume" : "Pause"}
            </Button>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => setConfirmClear(true)}
              disabled={clips.length === 0}
            >
              Clear
            </button>
          </div>
        </div>

        <div className="mt-3 flex items-center gap-1">
          {filters.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => setFilter(item.id)}
              className={clsx(
                "rounded-md px-2 py-1 text-[11px] font-medium transition",
                filter === item.id
                  ? "bg-citrus-400/[0.1] text-citrus-300"
                  : "text-mist-500 hover:bg-white/[0.04] hover:text-mist-300",
              )}
            >
              {item.label}
            </button>
          ))}
          <span className="ml-auto font-mono text-[9.5px] uppercase tracking-[0.12em] text-mist-500">
            {filtered.length} {filtered.length === 1 ? "clip" : "clips"}
          </span>
        </div>

        {paused && (
          <div className="mt-2 flex items-center gap-2 rounded-md border border-signal-warn/20 bg-signal-warn/[0.06] px-2.5 py-1.5 text-[11px] text-signal-warn">
            <span className="h-1.5 w-1.5 rounded-full bg-signal-warn" />
            Capture is paused — copies are not being recorded.
          </div>
        )}
      </div>

      <div className="scroll-area min-h-0 flex-1 overflow-y-auto px-2.5 pb-3">
        {loading ? (
          <div className="flex items-center justify-center gap-2 py-16 font-mono text-[10px] uppercase tracking-[0.16em] text-mist-500">
            <Spinner /> loading clips
          </div>
        ) : filtered.length === 0 ? (
          <EmptyState
            icon={search ? <SearchX size={18} /> : <ClipboardIcon size={18} />}
            title={search ? "No clips match your search" : "Nothing copied yet"}
            description={
              search
                ? "Try a different phrase, or clear the search to see everything."
                : "Copy anything anywhere on Windows — it shows up here within a second."
            }
          />
        ) : (
          <>
            {pinned.length > 0 && (
              <Section label="Pinned">
                {pinned.map((clip) => (
                  <ClipRow
                    key={clip.id}
                    clip={clip}
                    onCopy={copy}
                    onPin={togglePin}
                    onDelete={remove}
                  />
                ))}
              </Section>
            )}
            {groups.map(([label, items]) => (
              <Section key={label} label={label}>
                {items.map((clip) => (
                  <ClipRow
                    key={clip.id}
                    clip={clip}
                    onCopy={copy}
                    onPin={togglePin}
                    onDelete={remove}
                  />
                ))}
              </Section>
            ))}
          </>
        )}
      </div>

      {confirmClear && (
        <Modal
          title="Clear clipboard history?"
          subtitle="Pinned clips can be kept. This also removes the rows from Supabase."
          onClose={() => setConfirmClear(false)}
          footer={
            <>
              <Button variant="ghost" onClick={() => setConfirmClear(false)}>
                Cancel
              </Button>
              <Button
                variant="danger"
                onClick={() => void clearAll(false)}
                disabled={clearing}
              >
                Remove all
              </Button>
              <Button
                variant="primary"
                onClick={() => void clearAll(true)}
                disabled={clearing}
              >
                Keep pinned
              </Button>
            </>
          }
        >
          <p className="text-[12px] leading-relaxed text-mist-400">
            You have <span className="text-mist-100">{clips.length}</span> clips in
            the local vault. Deleting is immediate on this device and queued for the
            other devices.
          </p>
        </Modal>
      )}
    </div>
  );
}

function Section({ label, children }: { label: string; children: ReactNode }) {
  return (
    <section className="mb-1.5">
      <div className="sticky top-0 z-10 flex items-center gap-2 bg-ink-900/80 px-1.5 py-1.5 backdrop-blur">
        <span className="font-mono text-[9px] uppercase tracking-[0.16em] text-mist-500">
          {label}
        </span>
        <span className="h-px flex-1 bg-white/[0.045]" />
      </div>
      <div className="space-y-0.5">{children}</div>
    </section>
  );
}

function ClipRow({
  clip,
  onCopy,
  onPin,
  onDelete,
}: {
  clip: ClipItem;
  onCopy: (clip: ClipItem) => void;
  onPin: (clip: ClipItem) => void;
  onDelete: (clip: ClipItem) => void;
}) {
  const isImage = clip.kind === "image";

  return (
    <div
      role="button"
      tabIndex={0}
      onClick={() => void onCopy(clip)}
      onKeyDown={(event) => {
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          void onCopy(clip);
        }
      }}
      className="group relative flex cursor-default items-start gap-2.5 rounded-lg border border-transparent px-2 py-2 outline-none transition hover:border-white/[0.07] hover:bg-white/[0.028] focus-visible:border-citrus-400/30"
    >
      <span
        className={clsx(
          "mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md border",
          isImage
            ? "border-signal-info/20 bg-signal-info/[0.06] text-signal-info"
            : "border-white/[0.07] bg-white/[0.03] text-mist-400",
        )}
      >
        {isImage ? <ImageIcon size={12} /> : <ClipboardIcon size={12} />}
      </span>

      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.1em] text-mist-500">
          <span className="text-mist-400">{clip.sourceApp ?? "system"}</span>
          <span className="text-mist-600">·</span>
          <span>{relativeTime(clip.createdAt)}</span>
          {clip.pinned && (
            <span className="flex items-center gap-0.5 text-citrus-400/90">
              <Pin size={8} /> pinned
            </span>
          )}
          {!clip.synced && (
            <span className="rounded border border-signal-warn/20 px-1 text-[8px] text-signal-warn/90">
              local
            </span>
          )}
        </div>

        {isImage && clip.preview ? (
          <div className="mt-1.5 overflow-hidden rounded-md border border-white/[0.08]">
            <img
              src={clip.preview}
              alt="Clipboard capture"
              className="max-h-[110px] w-auto max-w-full object-contain"
              draggable={false}
            />
          </div>
        ) : (
          <p className="mt-1 line-clamp-2 whitespace-pre-wrap break-words font-mono text-[11.5px] leading-[1.55] text-mist-200">
            {clip.content}
          </p>
        )}
      </div>

      <div className="row-hover-actions absolute right-1.5 top-1.5 flex items-center gap-0.5 rounded-md border border-white/[0.08] bg-ink-850/95 p-0.5 shadow-panel">
        <button
          type="button"
          className="icon-btn h-6 w-6"
          title={clip.pinned ? "Unpin" : "Pin"}
          onClick={(event) => {
            event.stopPropagation();
            void onPin(clip);
          }}
        >
          {clip.pinned ? <PinOff size={11} /> : <Pin size={11} />}
        </button>
        <button
          type="button"
          className="icon-btn h-6 w-6"
          title="Copy"
          onClick={(event) => {
            event.stopPropagation();
            void onCopy(clip);
          }}
        >
          <Copy size={11} />
        </button>
        <button
          type="button"
          className="icon-btn h-6 w-6 hover:text-signal-danger"
          title="Delete"
          onClick={(event) => {
            event.stopPropagation();
            void onDelete(clip);
          }}
        >
          <Trash2 size={11} />
        </button>
      </div>
    </div>
  );
}
