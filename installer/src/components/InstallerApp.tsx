import { AnimatePresence, motion } from "framer-motion";
import { Minus, X } from "lucide-react";
import React, { useCallback, useEffect, useState } from "react";
import raLogo from "../assets/ra-logo.png";
import { useSystemTheme } from "../hooks/useSystemTheme";
import { InstallResult, TailscalePreflightResult } from "../types/installer";
import { StepComplete } from "./StepComplete";
import { StepInstalling } from "./StepInstalling";
import { StepOptions } from "./StepOptions";
import { StepWelcome } from "./StepWelcome";

type WizardStep = "welcome" | "options" | "installing" | "complete";
const STEPS: WizardStep[] = ["welcome", "options", "installing", "complete"];

export const InstallerApp: React.FC = () => {
  useSystemTheme();
  const [step, setStep] = useState<WizardStep>("welcome");
  const [tailscale, setTailscale] = useState<TailscalePreflightResult | null>(null);
  const [checkingTs, setCheckingTs] = useState(true);

  const [targetDir, setTargetDir] = useState("C:\\Users\\User\\AppData\\Local\\RA-Studio");
  const [createDesktopShortcut, setCreateDesktopShortcut] = useState(true);
  const [launchOnStartup, setLaunchOnStartup] = useState(true);

  const [percent, setPercent] = useState(0);
  const [stage, setStage] = useState("Preparing installation...");
  const [logs, setLogs] = useState<string[]>([]);
  const [installResult, setInstallResult] = useState<InstallResult | null>(null);

  const runTailscaleCheck = useCallback(async () => {
    setCheckingTs(true);
    try {
      const res = await window.installerBridge?.checkTailscale();
      if (res) setTailscale(res);
    } finally {
      setCheckingTs(false);
    }
  }, []);

  useEffect(() => {
    void runTailscaleCheck();
    void window.installerBridge?.getDefaultDir().then((dir) => {
      if (dir) setTargetDir(dir);
    });
  }, [runTailscaleCheck]);

  useEffect(() => {
    const off = window.installerBridge?.onProgress((evt) => {
      setPercent(evt.percent);
      setStage(evt.stage);
      setLogs((prev) => [...prev.slice(-100), evt.logLine]);
    });
    return () => off?.();
  }, []);

  const handleBrowse = async () => {
    const picked = await window.installerBridge?.browseDirectory(targetDir);
    if (picked) setTargetDir(picked);
  };

  const handleStartInstall = async () => {
    setStep("installing");
    setPercent(0);
    setLogs([]);
    setStage("Installing R&A Software Studio...");

    try {
      const result = await window.installerBridge?.startInstall({ targetDir, createDesktopShortcut, launchOnStartup });
      if (!result) throw new Error("Installer connection is unavailable.");
      setInstallResult(result);
    } catch (error) {
      setInstallResult({ success: false, targetDir, error: error instanceof Error ? error.message : "Installation failed." });
    }
    setStep("complete");
  };

  const currentIdx = STEPS.indexOf(step);

  return (
    <div className="w-screen h-screen p-2 bg-transparent select-none">
      <motion.div
        initial={{ opacity: 0, scale: 0.97 }}
        animate={{ opacity: 1, scale: 1 }}
        transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
        className="w-full h-full rounded-2xl bg-[#0D0F12] border border-white/10 shadow-2xl flex flex-col overflow-hidden"
      >
        {/* Minimalist Frameless Title Bar */}
        <header className="drag-region h-12 px-5 border-b border-white/[0.08] bg-[#14171C] flex items-center justify-between shrink-0">
          <div className="flex items-center gap-2.5">
            <img
              src={raLogo}
              alt="R&A Software Studio"
              className="w-6 h-6 rounded-md border border-white/15 object-cover"
            />
            <span className="text-[12.5px] font-semibold tracking-tight text-[#ECF0F6]">
              R&amp;A Software Studio
            </span>
            <span className="font-mono text-[9.5px] tracking-wider uppercase px-1.5 py-0.5 rounded bg-[#5B9BD5]/15 border border-[#5B9BD5]/35 text-[#7BB3E8]">
              1.0.0-alpha.3
            </span>
          </div>

          <div className="flex items-center gap-4">
            {/* Animated Step Indicator Pills */}
            <div className="flex items-center gap-1.5">
              {STEPS.map((s, idx) => (
                <motion.span
                  key={s}
                  layout
                  transition={{ type: "spring", stiffness: 420, damping: 32 }}
                  className={`h-1.5 rounded-full ${
                    idx === currentIdx
                      ? "w-5 bg-[#5B9BD5]"
                      : idx < currentIdx
                      ? "w-1.5 bg-emerald-400"
                      : "w-1.5 bg-white/15"
                  }`}
                />
              ))}
            </div>

            <div className="no-drag flex items-center gap-1">
              <button
                type="button"
                onClick={() => window.installerBridge?.minimizeWindow()}
                aria-label="Minimize"
                className="h-7 w-7 rounded-md hover:bg-white/10 text-slate-400 hover:text-white flex items-center justify-center transition-colors"
              >
                <Minus className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                disabled={step === "installing"}
                onClick={() => window.installerBridge?.closeWindow()}
                aria-label="Close"
                className="h-7 w-7 rounded-md hover:bg-rose-500/20 text-slate-400 hover:text-rose-400 flex items-center justify-center transition-colors disabled:opacity-30"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </header>

        <main className="flex-1 min-h-0 p-7 overflow-hidden">
          <AnimatePresence mode="wait">
            {step === "welcome" && (
              <StepWelcome
                key="welcome"
                tailscale={tailscale}
                checking={checkingTs}
                onRecheck={() => void runTailscaleCheck()}
                onDownloadTailscale={() => window.installerBridge?.openTailscaleDownload()}
                onNext={() => setStep("options")}
              />
            )}

            {step === "options" && (
              <StepOptions
                key="options"
                targetDir={targetDir}
                createDesktopShortcut={createDesktopShortcut}
                launchOnStartup={launchOnStartup}
                onChangeTargetDir={setTargetDir}
                onBrowseDir={() => void handleBrowse()}
                onToggleDesktop={() => setCreateDesktopShortcut((prev) => !prev)}
                onToggleStartup={() => setLaunchOnStartup((prev) => !prev)}
                onBack={() => setStep("welcome")}
                onStartInstall={() => void handleStartInstall()}
              />
            )}

            {step === "installing" && (
              <StepInstalling key="installing" percent={percent} stage={stage} logs={logs} />
            )}

            {step === "complete" && installResult && (
              <StepComplete
                key="complete"
                result={installResult}
                onLaunch={async () => (await window.installerBridge?.launchStudioAndQuit()) ?? false}
                onClose={() => window.installerBridge?.closeWindow()}
              />
            )}
          </AnimatePresence>
        </main>
      </motion.div>
    </div>
  );
};
