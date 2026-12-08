import { X } from "lucide-react";
import React, { useEffect, useRef } from "react";

export type SdlButtonVariant =
  | "primary"
  | "secondary"
  | "tertiary"
  | "ghost"
  | "danger-soft";

interface SdlButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: SdlButtonVariant;
  size?: "xs" | "sm" | "md";
}

export function SdlButton({
  variant = "secondary",
  size = "sm",
  className = "",
  disabled,
  type = "button",
  children,
  ...rest
}: SdlButtonProps) {
  const variantClasses: Record<SdlButtonVariant, string> = {
    primary:
      "bg-accent text-accent-foreground hover:opacity-92 shadow-xs border border-transparent",
    secondary:
      "bg-default text-default-foreground hover:bg-surface-tertiary border border-border",
    tertiary:
      "bg-surface-secondary text-foreground hover:bg-surface-tertiary border border-border/60",
    ghost:
      "bg-transparent text-muted hover:bg-surface-secondary hover:text-foreground border border-transparent",
    "danger-soft":
      "bg-danger/14 text-danger hover:bg-danger/22 border border-danger/25",
  };

  const sizeClasses = {
    xs: "h-7 px-2.5 text-[11px] rounded-lg gap-1",
    sm: "h-8 px-3 text-xs rounded-xl gap-1.5",
    md: "h-9 px-4 text-sm rounded-xl gap-2",
  };

  return (
    <button
      type={type}
      disabled={disabled}
      className={`inline-flex shrink-0 cursor-pointer items-center justify-center font-medium transition-all select-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent active:scale-[0.98] disabled:pointer-events-none disabled:opacity-50 ${variantClasses[variant]} ${sizeClasses[size]} ${className}`}
      {...rest}
    >
      {children}
    </button>
  );
}

export function SdlChip({
  color = "default",
  children,
  className = "",
}: {
  color?: "default" | "accent" | "success" | "warning" | "danger";
  children: React.ReactNode;
  className?: string;
}) {
  const styles = {
    default: "bg-surface-tertiary text-muted border-border/60",
    accent: "bg-accent/15 text-accent border-accent/25",
    success: "bg-success/16 text-success border-success/30",
    warning: "bg-warning/18 text-warning border-warning/30",
    danger: "bg-danger/15 text-danger border-danger/30",
  };

  return (
    <span
      className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] leading-tight font-medium ${styles[color]} ${className}`}
    >
      {children}
    </span>
  );
}

export function SdlCard({
  children,
  className = "",
}: {
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <div
      className={`rounded-2xl border border-border bg-surface text-surface-foreground shadow-surface ${className}`}
    >
      {children}
    </div>
  );
}

export function SdlSwitch({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  label: React.ReactNode;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      onClick={() => onChange(!checked)}
      className="flex cursor-pointer items-center gap-2.5 text-left text-xs text-foreground select-none focus-visible:outline-2 focus-visible:outline-accent"
    >
      <span
        className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors ${
          checked
            ? "border-accent bg-accent"
            : "border-border bg-surface-tertiary"
        }`}
      >
        <span
          className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow-xs transition-transform ${
            checked ? "translate-x-4" : "translate-x-0.5"
          }`}
        />
      </span>
      <span className="leading-snug">{label}</span>
    </button>
  );
}

export function SdlProgressBar({
  value,
  label,
  rightLabel,
}: {
  value: number;
  label?: string;
  rightLabel?: string;
}) {
  const clamped = Math.max(0, Math.min(100, value));
  return (
    <div className="flex w-full flex-col gap-1">
      {(label || rightLabel) && (
        <div className="flex justify-between text-[11px] text-muted">
          <span className="truncate">{label}</span>
          {rightLabel && <span className="font-mono tabular-nums">{rightLabel}</span>}
        </div>
      )}
      <div className="h-2 w-full overflow-hidden rounded-full bg-surface-tertiary">
        <div
          className="h-full rounded-full bg-accent transition-all duration-200"
          style={{ width: `${clamped}%` }}
        />
      </div>
    </div>
  );
}

/**
 * Stops keyboard events inside SocialDL dialogs/inputs from bubbling out to TikTok, YouTube,
 * X, or Instagram global shortcut handlers (which otherwise steal Space, M, F, K, /, numbers, etc.).
 */
function isolateKeyboardEvent(
  e: React.KeyboardEvent,
  onEscape?: () => void,
): void {
  if (e.key === "Escape" && onEscape) {
    e.preventDefault();
    e.stopPropagation();
    onEscape();
    return;
  }
  e.stopPropagation();
}

export function SdlModal({
  isOpen,
  onClose,
  title,
  headerExtra,
  footer,
  maxWidthClass = "max-w-md",
  children,
}: {
  isOpen: boolean;
  onClose: () => void;
  title: React.ReactNode;
  headerExtra?: React.ReactNode;
  footer?: React.ReactNode;
  maxWidthClass?: string;
  children: React.ReactNode;
}) {
  const dialogRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    const timer = window.setTimeout(() => {
      const auto = dialogRef.current?.querySelector<HTMLElement>("[data-autofocus='true']");
      auto?.focus();
    }, 30);
    return () => window.clearTimeout(timer);
  }, [isOpen]);

  if (!isOpen) return null;

  return (
    <div
      className="pointer-events-auto fixed inset-0 z-[2147483646] flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      onKeyDown={(e) => isolateKeyboardEvent(e, onClose)}
      onKeyUp={(e) => e.stopPropagation()}
      onKeyPress={(e) => e.stopPropagation()}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        className={`relative flex max-h-[88vh] w-full ${maxWidthClass} flex-col overflow-hidden rounded-2xl border border-border bg-overlay text-overlay-foreground shadow-2xl`}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="flex items-start justify-between gap-3 border-b border-separator px-5 pt-4 pb-3">
          <div className="min-w-0 flex-1">
            {headerExtra}
            <h2 className="text-base font-semibold text-foreground">{title}</h2>
          </div>
          <button
            type="button"
            aria-label="Close modal"
            onClick={onClose}
            className="flex h-7 w-7 shrink-0 cursor-pointer items-center justify-center rounded-full bg-surface-secondary text-muted transition-colors hover:bg-surface-tertiary hover:text-foreground"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-5 py-4">{children}</div>

        {footer && (
          <div className="border-t border-separator bg-surface/50 px-5 py-3">{footer}</div>
        )}
      </div>
    </div>
  );
}

export function SdlDrawer({
  isOpen,
  onClose,
  header,
  footer,
  children,
}: {
  isOpen: boolean;
  onClose: () => void;
  header: React.ReactNode;
  footer?: React.ReactNode;
  children: React.ReactNode;
}) {
  if (!isOpen) return null;

  return (
    <div
      className="pointer-events-auto fixed inset-0 z-[2147483645] flex justify-end bg-black/45 backdrop-blur-[2px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      onKeyDown={(e) => isolateKeyboardEvent(e, onClose)}
      onKeyUp={(e) => e.stopPropagation()}
      onKeyPress={(e) => e.stopPropagation()}
    >
      <aside
        role="dialog"
        aria-modal="true"
        className="relative flex h-full w-full max-w-[440px] flex-col border-l border-border bg-background text-foreground shadow-2xl"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="relative border-b border-separator px-4 pt-3.5 pb-3">
          <button
            type="button"
            aria-label="Close panel"
            onClick={onClose}
            className="absolute top-3.5 right-3.5 flex h-7 w-7 cursor-pointer items-center justify-center rounded-full bg-surface-secondary text-muted transition-colors hover:bg-surface-tertiary hover:text-foreground"
          >
            <X className="h-4 w-4" />
          </button>
          {header}
        </div>

        <div className="flex-1 overflow-y-auto px-4 py-3">{children}</div>

        {footer && <div className="border-t border-separator px-4 py-2.5">{footer}</div>}
      </aside>
    </div>
  );
}
