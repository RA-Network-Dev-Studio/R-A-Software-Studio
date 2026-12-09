import { motion } from "framer-motion";
import { Terminal } from "lucide-react";
import React, { useEffect, useRef } from "react";

interface StepInstallingProps {
  percent: number;
  stage: string;
  logs: string[];
}

export const StepInstalling: React.FC<StepInstallingProps> = ({ percent, stage, logs }) => {
  const logEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    logEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [logs]);

  return (
    <motion.div
      key="step-installing"
      initial={{ opacity: 0, x: 18 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: -18 }}
      transition={{ type: "spring", stiffness: 360, damping: 32 }}
      className="h-full flex flex-col justify-between gap-4"
    >
      <div className="space-y-3">
        <div className="flex items-end justify-between">
          <div>
            <div className="font-mono text-[10px] uppercase tracking-widest text-studio-accent">
              DEPLOYING PAYLOAD
            </div>
            <h2 className="text-[17px] font-semibold text-studio-text mt-0.5">{stage}</h2>
          </div>
          <span className="font-mono text-[20px] font-semibold text-studio-text tabular-nums">
            {percent}%
          </span>
        </div>

        {/* Precision Hardware Progress Bar */}
        <div className="h-2.5 w-full rounded-full bg-studio-surface border border-studio-border overflow-hidden">
          <motion.div
            className="h-full bg-studio-accent"
            initial={{ width: 0 }}
            animate={{ width: `${percent}%` }}
            transition={{ ease: "easeOut", duration: 0.2 }}
          />
        </div>
      </div>

      {/* Live Technical Terminal Log */}
      <div className="flex-1 min-h-0 rounded-lg bg-studio-panel border border-studio-border flex flex-col overflow-hidden">
        <div className="h-7 px-3 border-b border-studio-border bg-studio-panel flex items-center gap-2 font-mono text-[10px] text-studio-muted">
          <Terminal className="w-3 h-3 text-studio-accent" />
          <span>INSTALLER STREAM</span>
        </div>
        <div className="flex-1 overflow-y-auto p-3 font-mono text-[11px] leading-relaxed space-y-1 text-studio-muted">
          {logs.map((line, idx) => (
            <div
              key={`${idx}-${line.slice(0, 12)}`}
              className={
                line.startsWith("[ERROR]")
                  ? "text-studio-crimson"
                  : line.startsWith("[DONE]")
                  ? "text-studio-emerald"
                  : line.startsWith("[REGISTRY]") || line.startsWith("[SHORTCUT]")
                  ? "text-studio-text"
                  : "text-studio-muted"
              }
            >
              {line}
            </div>
          ))}
          <div ref={logEndRef} />
        </div>
      </div>
    </motion.div>
  );
};
