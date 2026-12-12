import { motion } from "framer-motion";
import { AlertTriangle, CheckCircle2, Play } from "lucide-react";
import React, { useState } from "react";
import { InstallResult } from "../types/installer";

interface StepCompleteProps {
  result: InstallResult;
  onLaunch: () => Promise<boolean>;
  onClose: () => void;
}

export const StepComplete: React.FC<StepCompleteProps> = ({ result, onLaunch, onClose }) => {
  const [launching, setLaunching] = useState(false);
  const [launchFailed, setLaunchFailed] = useState(false);

  const handleLaunch = async () => {
    setLaunching(true);
    setLaunchFailed(false);
    try {
      if (!(await onLaunch())) setLaunchFailed(true);
    } catch {
      setLaunchFailed(true);
    } finally {
      setLaunching(false);
    }
  };

  return (
    <motion.div
      initial={{ opacity: 0, scale: 0.96 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={{ opacity: 0, scale: 0.96 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="h-full flex flex-col justify-between"
    >
      <div className="flex-1 flex flex-col items-center justify-center text-center space-y-4">
        {result.success ? (
          <>
            <motion.div
              initial={{ scale: 0.6, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              transition={{ type: "spring", stiffness: 360, damping: 24 }}
              className="w-16 h-16 rounded-2xl bg-emerald-500/15 border border-emerald-400/35 flex items-center justify-center"
            >
              <CheckCircle2 className="w-8 h-8 text-emerald-400" />
            </motion.div>
            <motion.div
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.24, delay: 0.08 }}
            >
              <h2 className="text-[21px] font-bold text-[#ECF0F6] tracking-tight">
                R&amp;A Software Studio is Ready
              </h2>
              <p className="text-[13px] text-[#96A2B2] mt-1">
                Installation completed cleanly. You can launch the studio right now.
              </p>
            </motion.div>
            <div className="px-3.5 py-1.5 rounded-lg bg-[#14171C] border border-white/10 font-mono text-[11px] text-[#96A2B2] max-w-md truncate">
              {result.targetDir}
            </div>
          </>
        ) : (
          <>
            <div className="w-16 h-16 rounded-2xl bg-rose-500/15 border border-rose-400/35 flex items-center justify-center">
              <AlertTriangle className="w-8 h-8 text-rose-400" />
            </div>
            <div>
              <h2 className="text-[20px] font-semibold text-[#ECF0F6]">Installation Interrupted</h2>
              <p className="text-[12px] font-mono text-rose-400 mt-1 max-w-md">{result.error}</p>
            </div>
          </>
        )}
      </div>

      <div className="pt-4 border-t border-white/[0.08] flex items-center justify-end gap-2.5">
        <button
          type="button"
          onClick={onClose}
          className="h-10 px-4 rounded-xl bg-[#14171C] hover:bg-[#1A1E25] border border-white/10 text-[12.5px] text-[#96A2B2] hover:text-white transition-colors"
        >
          Close
        </button>

        {launchFailed && (
          <p role="alert" className="mr-auto text-[12px] text-rose-400">Could not launch Studio. Try again or open it from the Start menu.</p>
        )}
        {result.success && (
          <motion.button
            type="button"
            whileHover={{ scale: 1.02 }}
            whileTap={{ scale: 0.98 }}
            onClick={() => void handleLaunch()}
            disabled={launching}
            className="h-10 px-6 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13px] flex items-center gap-2 transition-colors"
          >
            <Play className="w-3.5 h-3.5 fill-current" />
            <span>Launch Studio</span>
          </motion.button>
        )}
      </div>
    </motion.div>
  );
};
