import { useEffect, useMemo, useState } from "react";
import {
  BookMarked,
  Check,
  Copy,
  Pencil,
  Plus,
  SearchX,
  Trash2,
} from "lucide-react";
import clsx from "clsx";
import { api } from "../lib/api";
import { relativeTime, truncate } from "../lib/format";
import type { NewSnippet, Snippet } from "../lib/types";
import { Button, EmptyState, Spinner } from "../components/ui";
import { Modal } from "../components/Modal";

const categories = ["general", "sql", "rust", "typescript", "shell", "work"];

export function SnippetsTab({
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
  const [snippets, setSnippets] = useState<Snippet[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [editor, setEditor] = useState<{ mode: "create" | "edit"; snippet?: Snippet } | null>(
    null,
  );
  const [confirmDelete, setConfirmDelete] = useState<Snippet | null>(null);
  const [saving, setSaving] = useState(false);
  const [justCopied, setJustCopied] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      try {
        const list = await api.listSnippets(search);
        if (cancelled) return;
        setSnippets(list);
        setSelectedId((current) => {
          if (current && list.some((item) => item.id === current)) return current;
          return list[0]?.id ?? null;
        });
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

  const selected = useMemo(
    () => snippets.find((item) => item.id === selectedId) ?? null,
    [snippets, selectedId],
  );

  const copy = async (snippet: Snippet) => {
    try {
      await api.copyText(snippet.content);
      setJustCopied(true);
      window.setTimeout(() => setJustCopied(false), 1400);
      onToast("Snippet copied", "success");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const save = async (input: NewSnippet) => {
    setSaving(true);
    try {
      if (editor?.mode === "edit" && editor.snippet) {
        const updated = await api.updateSnippet(editor.snippet.id, input);
        setSnippets((current) =>
          current.map((item) => (item.id === updated.id ? updated : item)),
        );
        setSelectedId(updated.id);
        onToast("Snippet updated", "success");
      } else {
        const created = await api.createSnippet(input);
        setSnippets((current) => [created, ...current]);
        setSelectedId(created.id);
        onToast("Snippet saved", "success");
      }
      setEditor(null);
      onChanged();
    } catch (error) {
      onToast(String(error), "danger");
    } finally {
      setSaving(false);
    }
  };

  const remove = async () => {
    if (!confirmDelete) return;
    try {
      await api.deleteSnippet(confirmDelete.id);
      setSnippets((current) => current.filter((item) => item.id !== confirmDelete.id));
      if (selectedId === confirmDelete.id) setSelectedId(null);
      setConfirmDelete(null);
      onToast("Snippet deleted");
      onChanged();
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-start justify-between px-4 pb-2.5 pt-3.5">
        <div>
          <h1 className="text-[17px] font-semibold tracking-[-0.01em] text-mist-100">
            Snippet vault
          </h1>
          <p className="mt-0.5 text-[11px] text-mist-500">
            Save what you reuse. Synced to every signed-in device.
          </p>
        </div>
        <Button variant="primary" onClick={() => setEditor({ mode: "create" })}>
          <Plus size={12} /> New snippet
        </Button>
      </div>

      <div className="flex min-h-0 flex-1 border-t border-white/[0.055]">
        <div className="flex w-[268px] shrink-0 flex-col border-r border-white/[0.055]">
          <div className="scroll-area min-h-0 flex-1 overflow-y-auto p-2">
            {loading ? (
              <div className="flex items-center justify-center gap-2 py-10 font-mono text-[10px] uppercase tracking-[0.16em] text-mist-500">
                <Spinner /> loading
              </div>
            ) : snippets.length === 0 ? (
              <EmptyState
                compact
                icon={search ? <SearchX size={16} /> : <BookMarked size={16} />}
                title={search ? "No matches" : "Your vault is empty"}
                description={
                  search
                    ? "Try another keyword."
                    : "Store commands, prompts and boilerplate you use often."
                }
              />
            ) : (
              snippets.map((snippet) => (
                <button
                  key={snippet.id}
                  type="button"
                  onClick={() => setSelectedId(snippet.id)}
                  className={clsx(
                    "mb-0.5 w-full rounded-lg border px-2.5 py-2 text-left transition",
                    selectedId === snippet.id
                      ? "border-citrus-400/20 bg-citrus-400/[0.055]"
                      : "border-transparent hover:border-white/[0.06] hover:bg-white/[0.03]",
                  )}
                >
                  <div className="flex items-center gap-1.5">
                    <span
                      className={clsx(
                        "truncate text-[12px] font-medium",
                        selectedId === snippet.id ? "text-citrus-200" : "text-mist-200",
                      )}
                    >
                      {snippet.title || "Untitled"}
                    </span>
                    {snippet.dirty && (
                      <span
                        className="ml-auto h-1 w-1 shrink-0 rounded-full bg-signal-warn"
                        title="Waiting to sync"
                      />
                    )}
                  </div>
                  <p className="mt-0.5 truncate font-mono text-[10px] text-mist-500">
                    {truncate(snippet.content, 64)}
                  </p>
                  <div className="mt-1 flex items-center gap-1.5">
                    <span className="rounded border border-white/[0.07] px-1 py-px font-mono text-[8px] uppercase tracking-[0.1em] text-mist-500">
                      {snippet.category}
                    </span>
                    <span className="font-mono text-[8.5px] text-mist-600">
                      {relativeTime(snippet.updatedAt)}
                    </span>
                  </div>
                </button>
              ))
            )}
          </div>
          <div className="flex items-center justify-between border-t border-white/[0.055] px-2.5 py-1.5 font-mono text-[9px] uppercase tracking-[0.12em] text-mist-600">
            <span>{snippets.length} saved</span>
            <span>Ctrl+2</span>
          </div>
        </div>

        <div className="flex min-w-0 flex-1 flex-col">
          {selected ? (
            <>
              <div className="shrink-0 px-4 pb-2.5 pt-3">
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <h2 className="truncate text-[14px] font-semibold text-mist-100">
                        {selected.title || "Untitled snippet"}
                      </h2>
                      {selected.isPinned && (
                        <span className="chip border-citrus-400/20 text-citrus-400/90">
                          pinned
                        </span>
                      )}
                    </div>
                    <div className="mt-1 flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.1em] text-mist-500">
                      <span>{selected.category}</span>
                      <span className="text-mist-600">·</span>
                      <span>updated {relativeTime(selected.updatedAt)}</span>
                      <span className="text-mist-600">·</span>
                      <span className={selected.dirty ? "text-signal-warn" : "text-mist-500"}>
                        {selected.dirty ? "queued" : "synced"}
                      </span>
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1">
                    <Button onClick={() => void copy(selected)}>
                      {justCopied ? <Check size={12} /> : <Copy size={12} />}
                      {justCopied ? "Copied" : "Copy"}
                    </Button>
                    <button
                      type="button"
                      className="icon-btn"
                      title="Edit"
                      onClick={() => setEditor({ mode: "edit", snippet: selected })}
                    >
                      <Pencil size={13} />
                    </button>
                    <button
                      type="button"
                      className="icon-btn hover:text-signal-danger"
                      title="Delete"
                      onClick={() => setConfirmDelete(selected)}
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                </div>
              </div>
              <div className="scroll-area min-h-0 flex-1 overflow-y-auto px-4 pb-4">
                <pre className="whitespace-pre-wrap break-words rounded-lg border border-white/[0.07] bg-black/25 p-3 font-mono text-[11.5px] leading-[1.65] text-mist-200">
                  {selected.content}
                </pre>
              </div>
            </>
          ) : (
            <EmptyState
              icon={<BookMarked size={18} />}
              title="Select a snippet"
              description="Pick something from the vault, or create a new snippet to get started."
              action={
                <Button variant="primary" onClick={() => setEditor({ mode: "create" })}>
                  <Plus size={12} /> New snippet
                </Button>
              }
            />
          )}
        </div>
      </div>

      {editor && (
        <SnippetEditor
          initial={editor.snippet}
          busy={saving}
          onClose={() => setEditor(null)}
          onSave={save}
        />
      )}

      {confirmDelete && (
        <Modal
          title="Delete this snippet?"
          subtitle="It will be removed from Supabase on the next sync."
          onClose={() => setConfirmDelete(null)}
          footer={
            <>
              <Button variant="ghost" onClick={() => setConfirmDelete(null)}>
                Cancel
              </Button>
              <Button variant="danger" onClick={() => void remove()}>
                Delete
              </Button>
            </>
          }
        >
          <p className="text-[12px] text-mist-400">
            <span className="text-mist-100">{confirmDelete.title || "Untitled"}</span>{" "}
            will be gone from all devices.
          </p>
        </Modal>
      )}
    </div>
  );
}

function SnippetEditor({
  initial,
  busy,
  onClose,
  onSave,
}: {
  initial?: Snippet;
  busy: boolean;
  onClose: () => void;
  onSave: (input: NewSnippet) => void;
}) {
  const [title, setTitle] = useState(initial?.title ?? "");
  const [category, setCategory] = useState(initial?.category ?? "general");
  const [content, setContent] = useState(initial?.content ?? "");
  const [pinned, setPinned] = useState(initial?.isPinned ?? false);

  return (
    <Modal
      title={initial ? "Edit snippet" : "New snippet"}
      subtitle="Snippets sync to your private Supabase rows only."
      onClose={onClose}
      width={560}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button
            variant="primary"
            disabled={busy || !content.trim()}
            onClick={() =>
              onSave({
                title: title.trim(),
                content,
                category: category.trim() || "general",
                isPinned: pinned,
              })
            }
          >
            {busy ? "Saving…" : initial ? "Save changes" : "Create snippet"}
          </Button>
        </>
      }
    >
      <div className="space-y-3">
        <div className="grid grid-cols-[1fr_150px] gap-2.5">
          <label className="block">
            <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
              Title
            </span>
            <input
              autoFocus
              className="field"
              value={title}
              onChange={(event) => setTitle(event.target.value)}
              placeholder="e.g. Supabase RLS starter"
            />
          </label>
          <label className="block">
            <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
              Category
            </span>
            <input
              className="field"
              value={category}
              onChange={(event) => setCategory(event.target.value)}
              placeholder="general"
            />
          </label>
        </div>

        <div className="flex flex-wrap gap-1">
          {categories.map((item) => (
            <button
              key={item}
              type="button"
              onClick={() => setCategory(item)}
              className={clsx(
                "rounded-full border px-2 py-0.5 font-mono text-[9px] uppercase tracking-[0.1em] transition",
                category === item
                  ? "border-citrus-400/30 bg-citrus-400/[0.08] text-citrus-300"
                  : "border-white/[0.07] text-mist-500 hover:text-mist-300",
              )}
            >
              {item}
            </button>
          ))}
        </div>

        <label className="block">
          <span className="mb-1 block font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
            Content
          </span>
          <textarea
            className="field scroll-area min-h-[160px] resize-none font-mono text-[11.5px] leading-relaxed"
            value={content}
            onChange={(event) => setContent(event.target.value)}
            placeholder="Paste the reusable text here…"
            spellCheck={false}
          />
        </label>

        <label className="flex items-center justify-between rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2">
          <span className="text-[11.5px] text-mist-300">Pin to the top of the vault</span>
          <input
            type="checkbox"
            checked={pinned}
            onChange={(event) => setPinned(event.target.checked)}
            className="h-3.5 w-3.5 accent-citrus-400"
          />
        </label>
      </div>
    </Modal>
  );
}
