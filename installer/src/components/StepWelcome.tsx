import { motion } from "framer-motion";
import { ArrowRight, CheckCircle2, Download, Radio, RefreshCw, ShieldAlert } from "lucide-react";
import React from "react";
import { TailscalePreflightResult } from "../types/installer";

interface StepWelcomeProps {
  tailscale: TailscalePreflightResult | null;
  checking: boolean;
  onRecheck: () => void;
  onDownloadTailscale: () => void;
  onNext: () => void;
}

export const StepWelcome: React.FC<StepWelcomeProps> = ({
  tailscale,
  checking,
  onRecheck,
  onDownloadTailscale,
  onNext,
}) => {
  const isHealthy = Boolean(tailscale?.installed && tailscale?.running);

  return (
    <motion.div
      key="step-welcome"
      initial={{ opacity: 0, x: 18 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: -18 }}
      transition={{ type: "spring", stiffness: 360, damping: 32 }}
      className="h-full flex flex-col justify-between"
    >
      <div className="space-y-5">
        {/* Hero Block */}
        <div className="flex items-start gap-4">
          <div className="w-14 h-14 rounded-xl bg-studio-surface border border-studio-borderStrong flex items-center justify-center shrink-0 relative">
            <div className="w-5 h-5 rounded-full bg-studio-accent" />
            <span className="absolute -bottom-1 -right-1 w-3 h-3 rounded-full bg-studio-emerald border-2 border-studio-canvas" />
          </div>
          <div>
            <div className="flex items-center gap-2.5">
              <h1 className="text-[22px] font-semibold tracking-tight text-studio-text">
                R&A Studio
              </h1>
              <span className="font-mono text-[10px] font-semibold uppercase tracking-widest px-2 py-0.5 rounded bg-studio-accent/15 border border-studio-accent/40 text-studio-accent">
                ALPHA 1.0.0
              </span>
            </div>
            <p className="mt-1 text-[13px] text-studio-muted leading-relaxed max-w-lg">
              Zero-cloud P2P collaborative desktop studio over Tailscale. Installs the desktop client,
              custom system tray, and local background sync engine.
            </p>
          </div>
        </div>

        {/* Live Tailscale Preflight Card */}
        <div className="rounded-lg bg-studio-panel border border-studio-border p-4 space-y-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Radio className="w-4 h-4 text-studio-accent" />
              <span className="font-mono text-[11px] uppercase tracking-wider text-studio-text font-semibold">
                Tailscale Network Preflight
              </span>
            </div>
            <button
              type="button"
              onClick={onRecheck}
              disabled={checking}
              className="h-6 px-2 rounded bg-studio-surface border border-studio-border hover:border-studio-borderStrong font-mono text-[10px] text-studio-muted hover:text-studio-text flex items-center gap-1.5 transition-colors disabled:opacity-50"
            >
              <RefreshCw className={`w-3 h-3 ${checking ? "animate-spin" : ""}`} />
              <span>RE-SCAN</span>
            </button>
          </div>

          <div className="p-3 rounded-md bg-studio-surface border border-studio-border flex items-center justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              {checking ? (
                <div className="w-4 h-4 rounded-full border-2 border-studio-accent border-t-transparent animate-spin shrink-0" />
              ) : isHealthy ? (
                <CheckCircle2 className="w-5 h-5 text-studio-emerald shrink-0" />
              ) : (
                <ShieldAlert className="w-5 h-5 text-studio-amber shrink-0" />
              )}
              <div className="min-w-0">
                <div className="text-[12.5px] font-medium text-studio-text">
                  {checking
                    ? "Inspecting local Tailscale daemon..."
                    : isHealthy
                    ? `Tailscale Online · ${tailscale?.hostName || "Ready"}`
                    : tailscale?.installed
                    ? "Tailscale Installed (Not Running)"
                    : "Tailscale Not Detected"}
                </div>
                <div className="font-mono text-[11px] text-studio-muted truncate">
                  {checking ? "Executing tailscale status --json" : tailscale?.detail}
                </div>
              </div>
            </div>

            {!checking && !tailscale?.installed && (
              <button
                type="button"
                onClick={onDownloadTailscale}
                className="shrink-0 h-8 px-3 rounded bg-studio-amber/15 border border-studio-amber/40 text-studio-amber hover:bg-studio-amber/25 font-mono text-[10.5px] font-semibold flex items-center gap-1.5 transition-colors"
              >
                <Download className="w-3.5 h-3.5" />
                <span>GET TAILSCALE</span>
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Footer CTA */}
      <div className="pt-4 border-t border-studio-border flex items-center justify-between">
        <span className="font-mono text-[10.5px] text-studio-subtle">
          WIN64 · LOCAL ENGINE SIDECAR INCLUDED
        </span>
        <button
          type="button"
          onClick={onNext}
          className="h-9 px-5 rounded-md bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12.5px] flex items-center gap-2 transition-colors"
        >
          <span>Configure Install</span>
          <ArrowRight className="w-4 h-4" />
        </button>
      </div>
    </motion.div>
  );
};
