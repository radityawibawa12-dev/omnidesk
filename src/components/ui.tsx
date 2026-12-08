import clsx from "clsx";
import type { ButtonHTMLAttributes, ReactNode } from "react";

type Variant = "default" | "primary" | "ghost" | "danger";

export function Button({
  variant = "default",
  className,
  children,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
  return (
    <button
      type="button"
      className={clsx(
        "btn",
        variant === "primary" && "btn-primary",
        variant === "ghost" && "btn-ghost",
        variant === "danger" && "btn-danger",
        className,
      )}
      {...props}
    >
      {children}
    </button>
  );
}

export function Toggle({
  checked,
  onChange,
  disabled,
  label,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  disabled?: boolean;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={clsx(
        "relative h-[22px] w-[38px] shrink-0 rounded-full border transition-colors duration-200",
        checked
          ? "border-citrus-400/40 bg-citrus-400/25"
          : "border-white/[0.1] bg-white/[0.05]",
        disabled && "pointer-events-none opacity-40",
      )}
    >
      <span
        className={clsx(
          "absolute top-1/2 h-[16px] w-[16px] -translate-y-1/2 rounded-full transition-all duration-200",
          checked
            ? "left-[19px] bg-citrus-300 shadow-[0_0_10px_rgba(216,243,107,0.45)]"
            : "left-[3px] bg-mist-400",
        )}
      />
    </button>
  );
}

export function SectionLabel({
  children,
  trailing,
}: {
  children: ReactNode;
  trailing?: ReactNode;
}) {
  return (
    <div className="mb-2 flex items-center justify-between">
      <span className="font-mono text-2xs uppercase tracking-[0.16em] text-mist-500">
        {children}
      </span>
      {trailing}
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
  compact,
}: {
  icon: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
  compact?: boolean;
}) {
  return (
    <div
      className={clsx(
        "flex flex-col items-center justify-center text-center",
        compact ? "gap-2 py-8" : "gap-3 py-16",
      )}
    >
      <div className="flex h-11 w-11 items-center justify-center rounded-xl border border-white/[0.07] bg-white/[0.03] text-mist-400">
        {icon}
      </div>
      <div className="space-y-1">
        <p className="text-[13px] font-medium text-mist-200">{title}</p>
        {description && (
          <p className="mx-auto max-w-[280px] text-[11.5px] leading-relaxed text-mist-500">
            {description}
          </p>
        )}
      </div>
      {action}
    </div>
  );
}

export function Spinner({ className }: { className?: string }) {
  return (
    <span
      className={clsx(
        "inline-block h-3.5 w-3.5 animate-spin rounded-full border-[1.5px] border-white/20 border-t-citrus-300",
        className,
      )}
    />
  );
}

export function Logo({ size = 26 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 48 48" fill="none" aria-hidden>
      <rect width="48" height="48" rx="12" fill="#14161B" />
      <path
        d="M36.5 17.2a15 15 0 1 0 1.9 11.6"
        stroke="#D8F36B"
        strokeWidth="4.6"
        strokeLinecap="round"
      />
      <circle cx="24" cy="24" r="3.1" fill="#D8F36B" />
      <circle cx="38.4" cy="31.8" r="2.2" fill="#14161B" />
    </svg>
  );
}
