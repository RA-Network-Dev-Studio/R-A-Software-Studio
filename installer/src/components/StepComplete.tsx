import { motion } from "framer-motion";
import { AlertTriangle, CheckCircle2, Play } from "lucide-react";
import React from "react";
import { InstallResult } from "../types/installer";

interface StepCompleteProps {
  result: InstallResult;
  onLaunch: () => void;
  onClose: () => void;
}

export const StepComplete: React.FC<StepCompleteProps> = ({ result, onLaunch, onClose }) => {
  return (
    <motion.div
      key="step-complete"
      initial={{ opacity: 0, scale: 0.97 }}
      animate={{ opacity: 1, scale: 1 }}
      transition={{ type: "spring", stiffness: 360, damping: 28 }}
      className="h-full flex flex-col justify-between"
    >
      <div className="flex-1 flex flex-col items-center justify-center text-center space-y-4">
        {result.success ? (
          <>
            <div className="w-14 h-14 rounded-2xl bg-studio-emerald/15 border border-studio-emerald/40 flex items-center justify-center">
              <CheckCircle2 className="w-7 h-7 text-studio-emerald" />
            </div>
            <div>
              <h2 className="text-[20px] font-semibold text-studio-text tracking-tight">
                R&A Studio Alpha 1.0.0 Ready
              </h2>
              <p className="text-[12.5px] text-studio-muted mt-1 max-w-md">
                Application binaries, local P2P engine, shortcuts, and Windows Apps registration completed cleanly.
              </p>
            </div>
            <div className="px-3 py-1.5 rounded bg-studio-surface border border-studio-border font-mono text-[11px] text-studio-muted">
              {result.targetDir}
            </div>
          </>
        ) : (
          <>
            <div className="w-14 h-14 rounded-2xl bg-studio-crimson/15 border border-studio-crimson/40 flex items-center justify-center">
              <AlertTriangle className="w-7 h-7 text-studio-crimson" />
            </div>
            <div>
              <h2 className="text-[20px] font-semibold text-studio-text tracking-tight">
                Installation Interrupted
              </h2>
              <p className="text-[12px] font-mono text-studio-crimson mt-1 max-w-lg">
                {result.error}
              </p>
            </div>
          </>
        )}
      </div>

      <div className="pt-4 border-t border-studio-border flex items-center justify-end gap-2">
        <button
          type="button"
          onClick={onClose}
          className="h-9 px-4 rounded-md bg-studio-surface border border-studio-border hover:border-studio-borderStrong text-[12px] text-studio-muted hover:text-studio-text transition-colors"
        >
          Close
        </button>

        {result.success && (
          <button
            type="button"
            onClick={onLaunch}
            className="h-9 px-5 rounded-md bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12.5px] flex items-center gap-2 transition-colors"
          >
            <Play className="w-3.5 h-3.5 fill-current" />
            <span>Launch Studio Alpha 1.0.0</span>
          </button>
        )}
      </div>
    </motion.div>
  );
};
