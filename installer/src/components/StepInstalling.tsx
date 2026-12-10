import { AnimatePresence, motion } from "framer-motion";
import { ChevronDown, ChevronUp } from "lucide-react";
import React, { useState } from "react";
import raLogo from "../assets/ra-logo.png";

interface StepInstallingProps {
  percent: number;
  stage: string;
  logs: string[];
}

export const StepInstalling: React.FC<StepInstallingProps> = ({ percent, stage, logs }) => {
  const [showDetails, setShowDetails] = useState(false);

  return (
    <motion.div
      initial={{ opacity: 0, x: 18 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: -18 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="h-full flex flex-col justify-center items-center gap-5"
    >
      <motion.div
        animate={{ scale: [1, 1.03, 1] }}
        transition={{ duration: 2.2, repeat: Infinity, ease: "easeInOut" }}
        className="p-1 rounded-2xl border border-[#5B9BD5]/35 bg-[#14171C]"
      >
        <img
          src={raLogo}
          alt="R&A Software Studio"
          className="w-16 h-16 rounded-xl object-cover"
        />
      </motion.div>

      <div className="w-full max-w-md space-y-3">
        <div className="flex items-end justify-between gap-2">
          <div className="min-w-0">
            <div className="text-[11px] font-medium text-[#7BB3E8]">Installing R&amp;A Software Studio</div>
            <h2 className="text-[15.5px] font-semibold text-[#ECF0F6] truncate mt-0.5">{stage}</h2>
          </div>
          <span className="font-mono text-[18px] font-bold text-[#ECF0F6] tabular-nums shrink-0">
            {percent}%
          </span>
        </div>

        <div className="h-2.5 w-full rounded-full bg-[#14171C] border border-white/10 overflow-hidden">
          <motion.div
            className="h-full rounded-full bg-gradient-to-r from-[#5B9BD5] to-[#7BB3E8]"
            initial={{ width: 0 }}
            animate={{ width: `${percent}%` }}
            transition={{ ease: [0.22, 1, 0.36, 1], duration: 0.28 }}
          />
        </div>

        <div className="flex justify-center pt-1">
          <button
            type="button"
            onClick={() => setShowDetails((prev) => !prev)}
            className="text-[11.5px] text-[#96A2B2] hover:text-[#ECF0F6] flex items-center gap-1 transition-colors"
          >
            <span>{showDetails ? "Hide Details" : "Show Details"}</span>
            {showDetails ? <ChevronUp className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
          </button>
        </div>

        <AnimatePresence>
          {showDetails && (
            <motion.div
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: 112 }}
              exit={{ opacity: 0, height: 0 }}
              transition={{ duration: 0.2 }}
              className="rounded-xl bg-[#080A0D] border border-white/10 p-3 overflow-y-auto font-mono text-[10.5px] text-[#96A2B2] space-y-1"
            >
              {logs.slice(-24).map((line, idx) => (
                <div key={`${idx}-${line.slice(0, 8)}`} className="truncate">
                  {line}
                </div>
              ))}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </motion.div>
  );
};
