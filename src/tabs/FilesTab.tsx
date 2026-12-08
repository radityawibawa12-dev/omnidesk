import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Check,
  Copy,
  FileArchive,
  FileText,
  FolderUp,
  Image as ImageIcon,
  Link2,
  Loader2,
  UploadCloud,
} from "lucide-react";
import clsx from "clsx";
import { api, isTauri } from "../lib/api";
import { formatBytes } from "../lib/format";
import { Button } from "../components/ui";

interface DropResult {
  id: string;
  name: string;
  size: number;
  url: string;
  failed?: boolean;
}

export function FilesTab({
  onToast,
}: {
  onToast: (message: string, tone?: "default" | "success" | "danger") => void;
}) {
  const [dragging, setDragging] = useState(false);
  const [results, setResults] = useState<DropResult[]>([]);
  const [uploading, setUploading] = useState(0);
  const [manualPath, setManualPath] = useState("");
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const dropRef = useRef<HTMLDivElement>(null);

  const uploadPaths = useCallback(
    async (paths: string[]) => {
      const clean = paths.filter((path) => path.trim().length > 0);
      if (clean.length === 0) return;

      setUploading((count) => count + clean.length);
      for (const path of clean) {
        const name = path.split(/[\\/]/).pop() ?? path;
        try {
          const result = await api.uploadFile(path, clean.length === 1);
          setResults((current) => [
            {
              id: `${Date.now()}-${name}`,
              name,
              size: result.bytes,
              url: result.signedUrl,
            },
            ...current,
          ]);
          if (clean.length === 1) {
            onToast("Uploaded · signed URL copied", "success");
          } else {
            onToast(`${name} uploaded`, "success");
          }
        } catch (error) {
          onToast(`${name}: ${String(error)}`, "danger");
        } finally {
          setUploading((count) => Math.max(0, count - 1));
        }
      }
    },
    [onToast],
  );

  useEffect(() => {
    if (!isTauri) return;
    let unlisten: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") {
          setDragging(true);
        } else if (event.payload.type === "drop") {
          setDragging(false);
          void uploadPaths(event.payload.paths);
        } else {
          setDragging(false);
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      unlisten?.();
    };
  }, [uploadPaths]);

  const browse = async () => {
    if (!isTauri) {
      onToast("File browsing is available in the desktop app — drop a file instead.");
      return;
    }
    try {
      await api.setModalOpen(true);
      const picked = await open({
        multiple: true,
        title: "Choose files to drop into OmniDesk",
      });
      await api.setModalOpen(false);
      if (!picked) return;
      const paths = Array.isArray(picked) ? picked : [picked];
      void uploadPaths(paths);
    } catch (error) {
      await api.setModalOpen(false);
      onToast(String(error), "danger");
    }
  };

  const copyUrl = async (item: DropResult) => {
    try {
      await api.copyText(item.url);
      setCopiedId(item.id);
      window.setTimeout(() => setCopiedId(null), 1500);
      onToast("Link copied", "success");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-start justify-between px-4 pb-2.5 pt-3.5">
        <div>
          <h1 className="text-[17px] font-semibold tracking-[-0.01em] text-mist-100">
            Quick file drop
          </h1>
          <p className="mt-0.5 text-[11px] text-mist-500">
            Small files to your other devices through a private signed link.
          </p>
        </div>
        <Button variant="primary" onClick={() => void browse()}>
          <FolderUp size={12} /> Browse files
        </Button>
      </div>

      <div className="flex min-h-0 flex-1 flex-col gap-2.5 px-4 pb-3">
        <div
          ref={dropRef}
          onDragOver={(event) => {
            if (!isTauri) {
              event.preventDefault();
              setDragging(true);
            }
          }}
          onDragLeave={() => setDragging(false)}
          onDrop={(event) => {
            if (isTauri) return;
            event.preventDefault();
            setDragging(false);
            const files = Array.from(event.dataTransfer.files).map((file) => file.name);
            void uploadPaths(files);
          }}
          onClick={() => void browse()}
          className={clsx(
            "group flex h-[150px] shrink-0 cursor-pointer flex-col items-center justify-center gap-1.5 rounded-xl border border-dashed transition",
            dragging
              ? "border-citrus-400/60 bg-citrus-400/[0.06]"
              : "border-white/[0.12] bg-white/[0.015] hover:border-white/[0.22] hover:bg-white/[0.025]",
          )}
        >
          <div
            className={clsx(
              "flex h-10 w-10 items-center justify-center rounded-xl border transition",
              dragging
                ? "border-citrus-400/40 bg-citrus-400/[0.12] text-citrus-300"
                : "border-white/[0.08] bg-white/[0.03] text-mist-400 group-hover:text-mist-200",
            )}
          >
            {uploading > 0 ? (
              <Loader2 size={18} className="animate-spin" />
            ) : (
              <UploadCloud size={18} />
            )}
          </div>
          <p className="text-[12px] font-medium text-mist-200">
            {uploading > 0
              ? `Uploading ${uploading} file${uploading === 1 ? "" : "s"}…`
              : dragging
                ? "Release to upload"
                : "Drop a file here"}
          </p>
          <p className="font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
            or click to browse · up to 20 MB · link lasts 7 days
          </p>
        </div>

        <form
          className="flex shrink-0 items-center gap-1.5"
          onSubmit={(event) => {
            event.preventDefault();
            void uploadPaths([manualPath]);
            setManualPath("");
          }}
        >
          <input
            className="field h-8 flex-1 font-mono text-[10.5px]"
            placeholder="Paste a full file path…"
            value={manualPath}
            onChange={(event) => setManualPath(event.target.value)}
            spellCheck={false}
          />
          <Button type="submit" disabled={!manualPath.trim()}>
            Upload path
          </Button>
        </form>

        <div className="surface flex min-h-0 flex-1 flex-col overflow-hidden">
          <div className="flex shrink-0 items-center justify-between border-b border-white/[0.055] px-3 py-1.5">
            <span className="font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
              this session
            </span>
            <span className="font-mono text-[9px] text-mist-600">
              {results.length} upload{results.length === 1 ? "" : "s"}
            </span>
          </div>

          <div className="scroll-area min-h-0 flex-1 overflow-y-auto p-1.5">
            {results.length === 0 ? (
              <div className="flex h-full flex-col items-center justify-center gap-1.5 text-center">
                <FileArchive size={16} className="text-mist-600" />
                <p className="text-[11px] text-mist-400">Nothing uploaded this session</p>
                <p className="max-w-[280px] text-[10px] leading-relaxed text-mist-600">
                  Uploads land in the private <span className="font-mono">omnidesk-uploads</span>{" "}
                  bucket under your user id, readable only by you.
                </p>
              </div>
            ) : (
              results.map((item) => (
                <div
                  key={item.id}
                  className="group flex items-center gap-2 rounded-lg px-2 py-1.5 transition hover:bg-white/[0.03]"
                >
                  <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-white/[0.07] bg-white/[0.03] text-mist-400">
                    {iconFor(item.name)}
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[11.5px] text-mist-200">{item.name}</p>
                    <p className="truncate font-mono text-[9px] text-mist-600">
                      {formatBytes(item.size)} · {item.url}
                    </p>
                  </div>
                  {item.failed ? (
                    <span className="font-mono text-[9px] text-signal-danger">failed</span>
                  ) : (
                    <button
                      type="button"
                      className="icon-btn h-6 w-6 shrink-0"
                      title="Copy signed link"
                      onClick={() => void copyUrl(item)}
                    >
                      {copiedId === item.id ? <Check size={11} /> : <Copy size={11} />}
                    </button>
                  )}
                </div>
              ))
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1.5 border-t border-white/[0.055] px-3 py-1.5 font-mono text-[9px] uppercase tracking-[0.1em] text-mist-600">
            <Link2 size={9} /> signed links expire automatically
          </div>
        </div>
      </div>
    </div>
  );
}

function iconFor(name: string) {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  if (["png", "jpg", "jpeg", "webp", "gif"].includes(ext)) return <ImageIcon size={13} />;
  if (["txt", "md", "log", "json", "csv"].includes(ext)) return <FileText size={13} />;
  return <FileArchive size={13} />;
}
