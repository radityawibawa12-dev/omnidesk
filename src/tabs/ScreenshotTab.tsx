import { useState } from "react";
import {
  Camera,
  Check,
  Copy,
  FolderOpen,
  Link2,
  RefreshCw,
  ScanText,
  TriangleAlert,
  UploadCloud,
} from "lucide-react";
import { api } from "../lib/api";
import type { ScreenshotResult, UploadResult } from "../lib/types";
import { Button, Spinner } from "../components/ui";

export function ScreenshotTab({
  onToast,
}: {
  onToast: (message: string, tone?: "default" | "success" | "danger") => void;
}) {
  const [shot, setShot] = useState<ScreenshotResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [upload, setUpload] = useState<UploadResult | null>(null);
  const [copied, setCopied] = useState<"ocr" | "url" | null>(null);

  const capture = async () => {
    setBusy(true);
    setUpload(null);
    try {
      const result = await api.captureScreenshot();
      setShot(result);
      if (result.ocrOk && result.ocrText) {
        onToast("Screen captured · text extracted", "success");
      } else {
        onToast("Screen captured", "success");
      }
    } catch (error) {
      onToast(String(error), "danger");
    } finally {
      setBusy(false);
    }
  };

  const copyOcr = async () => {
    if (!shot?.ocrText) return;
    try {
      await api.copyText(shot.ocrText);
      setCopied("ocr");
      window.setTimeout(() => setCopied(null), 1500);
      onToast("OCR text copied", "success");
    } catch (error) {
      onToast(String(error), "danger");
    }
  };

  const share = async () => {
    if (!shot) return;
    setUploading(true);
    try {
      const result = await api.uploadFile(shot.path, true);
      setUpload(result);
      onToast("Signed URL copied to clipboard", "success");
    } catch (error) {
      onToast(String(error), "danger");
    } finally {
      setUploading(false);
    }
  };

  const copyUrl = async () => {
    if (!upload) return;
    try {
      await api.copyText(upload.signedUrl);
      setCopied("url");
      window.setTimeout(() => setCopied(null), 1500);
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
            Screenshot & OCR
          </h1>
          <p className="mt-0.5 text-[11px] text-mist-500">
            Full desktop capture, on-device text extraction, private cloud link.
          </p>
        </div>
        {shot && (
          <div className="flex items-center gap-1.5">
            <Button onClick={() => void capture()} disabled={busy}>
              <RefreshCw size={12} /> Recapture
            </Button>
            <Button variant="primary" onClick={() => void share()} disabled={uploading}>
              {uploading ? <Spinner /> : <UploadCloud size={12} />}
              {uploading ? "Uploading…" : "Share"}
            </Button>
          </div>
        )}
      </div>

      {!shot ? (
        <div className="flex min-h-0 flex-1 items-center justify-center p-5">
          <div className="surface relative flex w-full max-w-[560px] flex-col items-center overflow-hidden px-8 py-9 text-center">
            <div className="noise-citrus pointer-events-none absolute inset-0 opacity-70" />
            <div className="relative mb-5 flex h-[92px] w-[92px] items-center justify-center">
              <span className="absolute inset-0 rounded-full border border-citrus-400/15" />
              <span className="absolute inset-[14px] rounded-full border border-citrus-400/20" />
              <span className="absolute inset-[28px] rounded-full border border-citrus-400/30" />
              <span className="relative flex h-10 w-10 items-center justify-center rounded-xl border border-citrus-400/30 bg-citrus-400/[0.1] text-citrus-300 shadow-glow">
                {busy ? <Spinner /> : <Camera size={18} />}
              </span>
            </div>
            <h2 className="relative text-[15px] font-semibold text-mist-100">
              Capture the whole desktop
            </h2>
            <p className="relative mt-1.5 max-w-[380px] text-[11.5px] leading-relaxed text-mist-500">
              Every monitor in one shot. Windows OCR extracts the text locally, and
              only an upload touches the network.
            </p>
            <Button
              variant="primary"
              className="relative mt-4 px-4 py-2"
              onClick={() => void capture()}
              disabled={busy}
            >
              {busy ? <Spinner /> : <Camera size={13} />}
              {busy ? "Capturing…" : "Capture screen"}
            </Button>
            <div className="relative mt-5 flex flex-wrap items-center justify-center gap-1.5">
              <span className="chip">multi-monitor</span>
              <span className="chip">
                <ScanText size={9} /> local OCR
              </span>
              <span className="chip">
                <Link2 size={9} /> signed link · 7d
              </span>
            </div>
          </div>
        </div>
      ) : (
        <div className="flex min-h-0 flex-1 gap-3 px-4 pb-3">
          <div className="flex min-w-0 flex-1 flex-col gap-2">
            <div className="surface relative flex min-h-0 flex-1 items-center justify-center overflow-hidden bg-black/30 p-2">
              <img
                src={shot.previewDataUrl}
                alt="Screen capture preview"
                className="max-h-full max-w-full rounded object-contain"
                draggable={false}
              />
              <div className="absolute left-2 top-2 rounded border border-white/[0.1] bg-ink-950/80 px-1.5 py-0.5 font-mono text-[8.5px] uppercase tracking-[0.1em] text-mist-400 backdrop-blur">
                {shot.width} × {shot.height}
              </div>
            </div>

            {upload ? (
              <div className="flex items-center gap-2 rounded-lg border border-signal-ok/20 bg-signal-ok/[0.05] px-2.5 py-1.5">
                <Check size={12} className="shrink-0 text-signal-ok" />
                <span className="truncate font-mono text-[9.5px] text-signal-ok/90">
                  {upload.signedUrl}
                </span>
                <button
                  type="button"
                  className="icon-btn ml-auto h-6 w-6 shrink-0"
                  title="Copy link again"
                  onClick={() => void copyUrl()}
                >
                  {copied === "url" ? <Check size={11} /> : <Copy size={11} />}
                </button>
              </div>
            ) : (
              <div className="flex items-center justify-between gap-2">
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => void api.revealPath(shot.path)}
                >
                  <FolderOpen size={12} /> Show file
                </button>
                <span className="truncate font-mono text-[9px] text-mist-600">
                  {shot.path}
                </span>
              </div>
            )}
          </div>

          <div className="flex w-[262px] shrink-0 flex-col">
            <div className="surface flex min-h-0 flex-1 flex-col">
              <div className="flex shrink-0 items-center justify-between border-b border-white/[0.06] px-2.5 py-1.5">
                <span className="flex items-center gap-1.5 font-mono text-[9px] uppercase tracking-[0.14em] text-mist-500">
                  <ScanText size={11} /> extracted text
                </span>
                <button
                  type="button"
                  className="icon-btn h-6 w-6"
                  title="Copy OCR text"
                  onClick={() => void copyOcr()}
                  disabled={!shot.ocrText}
                >
                  {copied === "ocr" ? <Check size={11} /> : <Copy size={11} />}
                </button>
              </div>

              {shot.ocrOk ? (
                shot.ocrText ? (
                  <pre className="scroll-area min-h-0 flex-1 overflow-y-auto whitespace-pre-wrap break-words p-2.5 font-mono text-[10.5px] leading-[1.6] text-mist-300">
                    {shot.ocrText}
                  </pre>
                ) : (
                  <div className="flex flex-1 flex-col items-center justify-center gap-1.5 p-4 text-center">
                    <ScanText size={16} className="text-mist-500" />
                    <p className="text-[11px] text-mist-400">No text found</p>
                    <p className="text-[10px] leading-relaxed text-mist-600">
                      The capture contained no recognisable text.
                    </p>
                  </div>
                )
              ) : (
                <div className="flex flex-1 flex-col items-center justify-center gap-2 p-4 text-center">
                  <TriangleAlert size={16} className="text-signal-warn" />
                  <p className="text-[11px] font-medium text-mist-300">
                    OCR unavailable
                  </p>
                  <p className="break-words text-[10px] leading-relaxed text-mist-600">
                    {shot.ocrError ?? "Install a Windows language pack with OCR support."}
                  </p>
                </div>
              )}

              <div className="flex shrink-0 items-center justify-between border-t border-white/[0.06] px-2.5 py-1.5 font-mono text-[9px] text-mist-600">
                <span>{shot.ocrText.length} chars</span>
                <span>{shot.ocrOk ? "on-device" : "failed"}</span>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
