import { motion } from "framer-motion";
import { ArrowLeft, Check, Download, FolderOpen } from "lucide-react";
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
      initial={{ opacity: 0, x: 18 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: -18 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="h-full flex flex-col justify-between"
    >
      <div className="space-y-6">
        <div>
          <h2 className="text-[18px] font-semibold text-[#ECF0F6] tracking-tight">Install Location</h2>
          <p className="text-[12.5px] text-[#96A2B2] mt-0.5">
            Choose where to install R&amp;A Software Studio and select your shortcuts.
          </p>
        </div>

        <div className="space-y-2">
          <label className="text-[12px] font-medium text-[#ECF0F6]">Destination Folder</label>
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={targetDir}
              onChange={(e) => onChangeTargetDir(e.target.value)}
              className="flex-1 h-10 px-3.5 rounded-xl bg-[#14171C] border border-white/10 font-mono text-[12px] text-[#ECF0F6] outline-none focus:border-[#5B9BD5]"
            />
            <button
              type="button"
              onClick={onBrowseDir}
              className="h-10 px-4 rounded-xl bg-[#1A1E25] hover:bg-[#222730] border border-white/10 text-[12.5px] font-medium text-[#ECF0F6] flex items-center gap-1.5 transition-colors"
            >
              <FolderOpen className="w-4 h-4 text-[#7BB3E8]" />
              <span>Browse</span>
            </button>
          </div>
        </div>

        <div className="space-y-2.5">
          <motion.button
            type="button"
            whileTap={{ scale: 0.99 }}
            onClick={onToggleDesktop}
            className={`w-full p-3.5 rounded-xl border text-left flex items-center justify-between transition-colors ${
              createDesktopShortcut
                ? "bg-[#5B9BD5]/[0.09] border-[#5B9BD5]/45"
                : "bg-[#14171C] border-white/10 hover:border-white/20"
            }`}
          >
            <div>
              <div className="text-[13px] font-medium text-[#ECF0F6]">Create Desktop Shortcut</div>
              <div className="text-[11.5px] text-[#96A2B2]">Add a shortcut on your Desktop</div>
            </div>
            <div
              className={`w-5 h-5 rounded-md border flex items-center justify-center transition-colors ${
                createDesktopShortcut
                  ? "bg-[#5B9BD5] border-[#5B9BD5] text-[#0D0F12]"
                  : "border-white/25"
              }`}
            >
              {createDesktopShortcut && <Check className="w-3.5 h-3.5 stroke-[3]" />}
            </div>
          </motion.button>

          <motion.button
            type="button"
            whileTap={{ scale: 0.99 }}
            onClick={onToggleStartup}
            className={`w-full p-3.5 rounded-xl border text-left flex items-center justify-between transition-colors ${
              launchOnStartup
                ? "bg-[#5B9BD5]/[0.09] border-[#5B9BD5]/45"
                : "bg-[#14171C] border-white/10 hover:border-white/20"
            }`}
          >
            <div>
              <div className="text-[13px] font-medium text-[#ECF0F6]">Start with Windows</div>
              <div className="text-[11.5px] text-[#96A2B2]">Open automatically when you sign in</div>
            </div>
            <div
              className={`w-5 h-5 rounded-md border flex items-center justify-center transition-colors ${
                launchOnStartup
                  ? "bg-[#5B9BD5] border-[#5B9BD5] text-[#0D0F12]"
                  : "border-white/25"
              }`}
            >
              {launchOnStartup && <Check className="w-3.5 h-3.5 stroke-[3]" />}
            </div>
          </motion.button>
        </div>
      </div>

      <div className="pt-4 border-t border-white/[0.08] flex items-center justify-between">
        <button
          type="button"
          onClick={onBack}
          className="h-10 px-4 rounded-xl bg-[#14171C] hover:bg-[#1A1E25] border border-white/10 text-[12.5px] text-[#96A2B2] hover:text-white flex items-center gap-1.5 transition-colors"
        >
          <ArrowLeft className="w-3.5 h-3.5" />
          <span>Back</span>
        </button>

        <motion.button
          type="button"
          whileHover={{ scale: 1.02 }}
          whileTap={{ scale: 0.98 }}
          disabled={!targetDir.trim()}
          onClick={onStartInstall}
          className="h-10 px-6 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13px] flex items-center gap-2 transition-colors disabled:opacity-40"
        >
          <Download className="w-4 h-4" />
          <span>Install</span>
        </motion.button>
      </div>
    </motion.div>
  );
};
