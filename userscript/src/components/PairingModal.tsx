import { Button, Chip, Input, Label, Modal, TextField } from "@heroui/react";
import { KeyRound, ShieldCheck, Terminal } from "lucide-react";
import React, { useState } from "react";
import { BridgeApiError } from "../api/client";
import type { ErrorExplanation } from "../api/types";
import type { TranslationDictionary } from "../i18n/translations";

interface PairingModalProps {
  isOpen: boolean;
  onOpenChange: (open: boolean) => void;
  portalContainer: HTMLElement | null;
  port: number;
  onChangePort: (port: number) => Promise<void>;
  onPairSubmit: (code: string) => Promise<void>;
  t: TranslationDictionary;
}

export function PairingModal({
  isOpen,
  onOpenChange,
  portalContainer,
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

  if (!portalContainer) return null;

  return (
    <Modal>
      <Modal.Backdrop
        isOpen={isOpen}
        onOpenChange={onOpenChange}
        UNSTABLE_portalContainer={portalContainer}
      >
        <Modal.Container placement="center" size="md">
          <Modal.Dialog className="border border-border bg-overlay text-overlay-foreground shadow-overlay">
            <Modal.CloseTrigger />
            <Modal.Header className="flex flex-col items-start gap-2">
              <div className="flex items-center gap-2">
                <Chip color="accent" size="sm" variant="soft">
                  <ShieldCheck className="mr-1 inline h-3.5 w-3.5" />
                  Loopback Security
                </Chip>
                <Chip size="sm" variant="secondary">
                  127.0.0.1:{port}
                </Chip>
              </div>
              <Modal.Heading className="text-lg font-semibold text-foreground">
                {t.pairingTitle}
              </Modal.Heading>
              <p className="text-xs leading-relaxed text-muted">{t.pairingSubtitle}</p>
            </Modal.Header>

            <form onSubmit={handleSubmit}>
              <Modal.Body className="flex flex-col gap-4">
                <TextField
                  className="w-full"
                  name="pairingCode"
                  value={code}
                  onChange={setCode}
                  isRequired
                >
                  <Label className="text-xs font-medium text-foreground">
                    {t.pairingCodeLabel}
                  </Label>
                  <Input
                    autoFocus
                    className="font-mono tracking-widest uppercase"
                    placeholder={t.pairingPlaceholder}
                  />
                </TextField>

                <TextField
                  className="w-full"
                  name="bridgePort"
                  value={portInput}
                  onChange={setPortInput}
                >
                  <Label className="text-xs font-medium text-muted">{t.settingsPort}</Label>
                  <Input className="font-mono text-sm" placeholder="9847" />
                </TextField>

                <div className="flex items-center gap-2 rounded-xl bg-surface-secondary p-3 text-xs text-muted">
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
              </Modal.Body>

              <Modal.Footer className="flex justify-end gap-2">
                <Button
                  type="button"
                  variant="tertiary"
                  size="sm"
                  onPress={() => onOpenChange(false)}
                >
                  {t.cancel}
                </Button>
                <Button
                  type="submit"
                  variant="primary"
                  size="sm"
                  isDisabled={submitting || code.trim().length < 4}
                >
                  <KeyRound className="mr-1.5 h-3.5 w-3.5" />
                  {submitting ? "Verifying..." : t.pairingConnect}
                </Button>
              </Modal.Footer>
            </form>
          </Modal.Dialog>
        </Modal.Container>
      </Modal.Backdrop>
    </Modal>
  );
}
