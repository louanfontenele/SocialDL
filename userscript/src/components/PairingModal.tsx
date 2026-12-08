import { KeyRound, ShieldCheck, Terminal } from "lucide-react";
import React, { useState } from "react";
import { BridgeApiError } from "../api/client";
import type { ErrorExplanation } from "../api/types";
import type { TranslationDictionary } from "../i18n/translations";
import { SdlButton, SdlChip, SdlModal } from "./ShadowPrimitives";

interface PairingModalProps {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
  port: number;
  onChangePort: (port: number) => Promise<void>;
  onPairSubmit: (code: string) => Promise<void>;
  t: TranslationDictionary;
}

export function PairingModal({
  isOpen,
  onOpenChange,
  port,
  onChangePort,
  onPairSubmit,
  t,
}: PairingModalProps) {
  const [code, setCode] = useState("");
  const [portInput, setPortInput] = useState(String(port));
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<ErrorExplanation | null>(null);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!code.trim()) return;
    setSubmitting(true);
    setError(null);
    try {
      const parsedPort = Number(portInput);
      if (!Number.isNaN(parsedPort) && parsedPort !== port && parsedPort >= 1024) {
        await onChangePort(parsedPort);
      }
      await onPairSubmit(code.trim());
      setCode("");
      onOpenChange(false);
    } catch (err) {
      if (err instanceof BridgeApiError) {
        setError(err.explanation);
      } else {
        setError({
          code: "ERR_BRIDGE_UNREACHABLE",
          message: err instanceof Error ? err.message : "Could not reach local bridge",
          component: "Local Bridge Connection",
          possible_cause: `SocialDL executable is not running on 127.0.0.1:${portInput}.`,
          remediation: "Launch `socialdl` on your computer and try again.",
          retry_recommended: true,
        });
      }
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <SdlModal
      isOpen={isOpen}
      onClose={() => onOpenChange(false)}
      title={t.pairingTitle}
      headerExtra={
        <div className="mb-2 flex items-center gap-2">
          <SdlChip color="accent">
            <ShieldCheck className="h-3.5 w-3.5" />
            Loopback Security
          </SdlChip>
          <SdlChip>127.0.0.1:{port}</SdlChip>
        </div>
      }
      footer={
        <div className="flex justify-end gap-2">
          <SdlButton variant="tertiary" onClick={() => onOpenChange(false)}>
            {t.cancel}
          </SdlButton>
          <SdlButton
            variant="primary"
            disabled={submitting || code.trim().length < 4}
            onClick={(e) => void handleSubmit(e as unknown as React.FormEvent)}
          >
            <KeyRound className="h-3.5 w-3.5" />
            {submitting ? "Verifying..." : t.pairingConnect}
          </SdlButton>
        </div>
      }
    >
      <form onSubmit={(e) => void handleSubmit(e)} className="flex flex-col gap-4">
        <p className="text-xs leading-relaxed text-muted">{t.pairingSubtitle}</p>

        <label className="flex flex-col gap-1.5">
          <span className="text-xs font-medium text-foreground">
            {t.pairingCodeLabel} <span className="text-danger">*</span>
          </span>
          <input
            data-autofocus="true"
            type="text"
            value={code}
            onChange={(e) => setCode(e.target.value.toUpperCase())}
            placeholder={t.pairingPlaceholder}
            autoComplete="off"
            spellCheck={false}
            className="h-10 w-full rounded-xl border border-border bg-surface-secondary px-3 font-mono text-sm tracking-widest text-foreground uppercase placeholder:text-muted focus:border-accent focus:outline-2 focus:outline-accent/30"
          />
        </label>

        <label className="flex flex-col gap-1.5">
          <span className="text-xs font-medium text-muted">{t.settingsPort}</span>
          <input
            type="number"
            min={1024}
            max={65535}
            value={portInput}
            onChange={(e) => setPortInput(e.target.value)}
            placeholder="9847"
            className="h-9 w-full rounded-xl border border-border bg-surface-secondary px-3 font-mono text-xs text-foreground placeholder:text-muted focus:border-accent focus:outline-2 focus:outline-accent/30"
          />
        </label>

        <div className="flex items-center gap-2 rounded-xl border border-border/60 bg-surface-secondary p-3 text-xs text-muted">
          <Terminal className="h-4 w-4 shrink-0 text-foreground" />
          <span>{t.pairingHintCli}</span>
        </div>

        {error && (
          <div
            role="alert"
            className="flex flex-col gap-1 rounded-xl border border-danger/30 bg-danger/10 p-3 text-xs text-foreground"
          >
            <div className="font-semibold text-danger">
              [{error.code}] {error.message}
            </div>
            <div className="text-muted">
              <strong>Cause:</strong> {error.possible_cause}
            </div>
            <div className="text-foreground">
              <strong>Fix:</strong> {error.remediation}
            </div>
          </div>
        )}

        <button type="submit" className="hidden" aria-hidden="true" />
      </form>
    </SdlModal>
  );
}
