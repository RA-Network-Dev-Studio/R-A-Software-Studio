import { motion } from "framer-motion";
import { ArrowRight, CheckCircle2, Download, RefreshCw, ShieldAlert } from "lucide-react";
import React from "react";
import raLogo from "../assets/ra-logo.png";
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
      initial={{ opacity: 0, x: 18 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: -18 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="h-full flex flex-col justify-between"
    >
      <div className="flex-1 flex flex-col items-center justify-center text-center space-y-5">
        <motion.img
          src={raLogo}
          alt="R&A Software Studio"
          initial={{ opacity: 0, scale: 0.88 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
          className="w-20 h-20 rounded-2xl border border-white/15 shadow-2xl object-cover"
        />

        <motion.div
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.24, delay: 0.06 }}
          className="space-y-1.5"
        >
          <div className="inline-flex items-center gap-2.5">
            <h1 className="text-[24px] font-bold tracking-tight text-[#ECF0F6]">
              R&amp;A Software Studio
            </h1>
            <span className="font-mono text-[10px] font-semibold uppercase tracking-widest px-2 py-0.5 rounded-md bg-[#5B9BD5]/15 border border-[#5B9BD5]/35 text-[#7BB3E8]">
              1.0.0-alpha.3
            </span>
          </div>
          <p className="text-[13.5px] text-[#96A2B2] max-w-md mx-auto leading-relaxed">
            Your unified collaborative desktop workspace for live sync, voice, and screen sharing.
          </p>
        </motion.div>

        <motion.div
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.24, delay: 0.12 }}
          className="w-full max-w-md px-4 py-3 rounded-xl bg-[#14171C] border border-white/10 flex items-center justify-between gap-3"
        >
          <div className="flex items-center gap-2.5 min-w-0">
            {checking ? (
              <div className="w-4 h-4 rounded-full border-2 border-[#5B9BD5] border-t-transparent animate-spin shrink-0" />
            ) : isHealthy ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            ) : (
              <ShieldAlert className="w-4 h-4 text-amber-400 shrink-0" />
            )}
            <span className="text-[12.5px] font-medium text-[#ECF0F6] truncate">
              {checking
                ? "Checking Tailscale..."
                : isHealthy
                ? "Tailscale Ready"
                : tailscale?.installed
                ? "Tailscale Installed (Not Connected)"
                : "Tailscale Not Installed"}
            </span>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            {!checking && !tailscale?.installed && (
              <button
                type="button"
                onClick={onDownloadTailscale}
                className="h-7 px-2.5 rounded-lg bg-amber-400/15 border border-amber-400/35 text-amber-300 hover:bg-amber-400/25 text-[11px] font-semibold flex items-center gap-1.5 transition-colors"
              >
                <Download className="w-3 h-3" />
                <span>Install Tailscale</span>
              </button>
            )}
            <button
              type="button"
              onClick={onRecheck}
              disabled={checking}
              aria-label="Refresh status"
              className="h-7 w-7 rounded-lg bg-white/[0.04] hover:bg-white/10 border border-white/10 text-slate-400 hover:text-white flex items-center justify-center transition-colors disabled:opacity-40"
            >
              <RefreshCw className={`w-3 h-3 ${checking ? "animate-spin" : ""}`} />
            </button>
          </div>
        </motion.div>
      </div>

      <div className="pt-4 border-t border-white/[0.08] flex items-center justify-between">
        <span className="text-[11.5px] text-[#667282]">Windows 64-bit Installer</span>
        <motion.button
          type="button"
          whileHover={{ scale: 1.02 }}
          whileTap={{ scale: 0.98 }}
          onClick={onNext}
          className="h-10 px-6 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13px] flex items-center gap-2 transition-colors"
        >
          <span>Continue</span>
          <ArrowRight className="w-4 h-4" />
        </motion.button>
      </div>
    </motion.div>
  );
};
