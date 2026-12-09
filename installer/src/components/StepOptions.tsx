import { motion } from "framer-motion";
import { ArrowLeft, Check, FolderOpen, Rocket } from "lucide-react";
import React from "react";

interface StepOptionsProps {
  targetDir: string;
  createDesktopShortcut: boolean;
  launchOnStartup: boolean;
  onChangeTargetDir: (dir: string) => void;
  onBrowseDir: () => void;
  onToggleDesktop: () => void;
  onToggleStartup: () => void;
  onBack: () => void;
  onStartInstall: () => void;
}

export const StepOptions: React.FC<StepOptionsProps> = ({
  targetDir,
  createDesktopShortcut,
  launchOnStartup,
  onChangeTargetDir,
  onBrowseDir,
  onToggleDesktop,
  onToggleStartup,
  onBack,
  onStartInstall,
}) => {
  return (
    <motion.div
      key="step-options"
      initial={{ opacity: 0, x: 18 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: -18 }}
      transition={{ type: "spring", stiffness: 360, damping: 32 }}
      className="h-full flex flex-col justify-between"
    >
      <div className="space-y-5">
        <div>
          <h2 className="text-[17px] font-semibold text-studio-text tracking-tight">
            Installation Configuration
          </h2>
          <p className="text-[12.5px] text-studio-muted mt-0.5">
            Choose destination path and Windows integration preferences.
          </p>
        </div>

        {/* Target Directory Picker */}
        <div className="space-y-1.5">
          <label className="font-mono text-[10.5px] uppercase tracking-wider text-studio-muted">
            Destination Directory
          </label>
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={targetDir}
              onChange={(e) => onChangeTargetDir(e.target.value)}
              className="flex-1 h-9 px-3 rounded-md bg-studio-surface border border-studio-border font-mono text-[12px] text-studio-text outline-none focus:border-studio-accent"
            />
            <button
              type="button"
              onClick={onBrowseDir}
              className="h-9 px-3.5 rounded-md bg-studio-elevated border border-studio-borderStrong hover:border-studio-text/40 text-[12px] text-studio-text flex items-center gap-1.5 transition-colors"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              <span>Browse</span>
            </button>
          </div>
        </div>

        {/* Tactile Studio Checkboxes */}
        <div className="space-y-2.5">
          <button
            type="button"
            onClick={onToggleDesktop}
            className={`w-full p-3 rounded-lg border text-left flex items-center justify-between transition-colors ${
              createDesktopShortcut
                ? "bg-studio-surface border-studio-accent/50"
                : "bg-studio-panel border-studio-border hover:border-studio-borderStrong"
            }`}
          >
            <div>
              <div className="text-[13px] font-medium text-studio-text">
                Create Desktop Shortcut
              </div>
              <div className="text-[11.5px] text-studio-muted">
                Places a R&A Studio Alpha 1.0.0 shortcut on your Windows Desktop.
              </div>
            </div>
            <div
              className={`w-5 h-5 rounded border flex items-center justify-center transition-colors ${
                createDesktopShortcut
                  ? "bg-studio-accent border-studio-accent text-[#0B0C0E]"
                  : "bg-studio-canvas border-studio-borderStrong"
              }`}
            >
              {createDesktopShortcut && <Check className="w-3.5 h-3.5 stroke-[3]" />}
            </div>
          </button>

          <button
            type="button"
            onClick={onToggleStartup}
            className={`w-full p-3 rounded-lg border text-left flex items-center justify-between transition-colors ${
              launchOnStartup
                ? "bg-studio-surface border-studio-accent/50"
                : "bg-studio-panel border-studio-border hover:border-studio-borderStrong"
            }`}
          >
            <div>
              <div className="text-[13px] font-medium text-studio-text">
                Launch on Windows Startup
              </div>
              <div className="text-[11.5px] text-studio-muted">
                Starts R&A Studio and the local P2P sync tray automatically on sign-in.
              </div>
            </div>
            <div
              className={`w-5 h-5 rounded border flex items-center justify-center transition-colors ${
                launchOnStartup
                  ? "bg-studio-accent border-studio-accent text-[#0B0C0E]"
                  : "bg-studio-canvas border-studio-borderStrong"
              }`}
            >
              {launchOnStartup && <Check className="w-3.5 h-3.5 stroke-[3]" />}
            </div>
          </button>
        </div>
      </div>

      {/* Footer Navigation */}
      <div className="pt-4 border-t border-studio-border flex items-center justify-between">
        <button
          type="button"
          onClick={onBack}
          className="h-9 px-3.5 rounded-md bg-studio-surface border border-studio-border hover:border-studio-borderStrong text-[12px] text-studio-muted hover:text-studio-text flex items-center gap-1.5 transition-colors"
        >
          <ArrowLeft className="w-3.5 h-3.5" />
          <span>Back</span>
        </button>

        <button
          type="button"
          disabled={!targetDir.trim()}
          onClick={onStartInstall}
          className="h-9 px-5 rounded-md bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12.5px] flex items-center gap-2 transition-colors disabled:opacity-40"
        >
          <Rocket className="w-4 h-4" />
          <span>Install Now</span>
        </button>
      </div>
    </motion.div>
  );
};
