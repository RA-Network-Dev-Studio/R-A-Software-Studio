import { AnimatePresence } from "framer-motion";
import { Minus, X } from "lucide-react";
import React, { useCallback, useEffect, useState } from "react";
import { useSystemTheme } from "../hooks/useSystemTheme";
import { InstallResult, TailscalePreflightResult } from "../types/installer";
import { StepComplete } from "./StepComplete";
import { StepInstalling } from "./StepInstalling";
import { StepOptions } from "./StepOptions";
import { StepWelcome } from "./StepWelcome";

type WizardStep = "welcome" | "options" | "installing" | "complete";

const STEP_LABELS: Array<{ id: WizardStep; label: string }> = [
  { id: "welcome", label: "01 PREFLIGHT" },
  { id: "options", label: "02 CONFIG" },
  { id: "installing", label: "03 DEPLOY" },
  { id: "complete", label: "04 LAUNCH" },
];

export const InstallerApp: React.FC = () => {
  useSystemTheme();
  const [step, setStep] = useState<WizardStep>("welcome");
  const [tailscale, setTailscale] = useState<TailscalePreflightResult | null>(null);
  const [checkingTs, setCheckingTs] = useState(true);

  const [targetDir, setTargetDir] = useState("C:\\Users\\User\\AppData\\Local\\RA-Studio");
  const [createDesktopShortcut, setCreateDesktopShortcut] = useState(true);
  const [launchOnStartup, setLaunchOnStartup] = useState(true);

  const [percent, setPercent] = useState(0);
  const [stage, setStage] = useState("Initializing...");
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
      setLogs((prev) => [...prev.slice(-140), evt.logLine]);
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
    setStage("Preparing installation...");

    const result = await window.installerBridge?.startInstall({
      targetDir,
      createDesktopShortcut,
      launchOnStartup,
    });

    if (result) {
      setInstallResult(result);
      setStep("complete");
    }
  };

  return (
    <div className="w-screen h-screen p-2 bg-transparent">
      <div className="w-full h-full rounded-xl bg-studio-canvas border border-studio-borderStrong shadow-2xl flex flex-col overflow-hidden studio-grid">
        {/* Frameless Title Bar */}
        <header className="drag-region h-11 px-4 bg-studio-panel border-b border-studio-border flex items-center justify-between shrink-0">
          <div className="flex items-center gap-4">
            <div className="flex items-center gap-2">
              <span className="w-2 h-2 rounded-full bg-studio-accent" />
              <span className="font-mono text-[11px] font-semibold tracking-wider text-studio-text">
                R&A STUDIO SETUP
              </span>
            </div>

            {/* Stepper Pills */}
            <div className="flex items-center gap-1.5">
              {STEP_LABELS.map((s) => (
                <span
                  key={s.id}
                  className={`font-mono text-[9.5px] px-1.5 py-0.5 rounded border ${
                    step === s.id
                      ? "bg-studio-surface border-studio-accent/60 text-studio-accent"
                      : "border-transparent text-studio-subtle"
                  }`}
                >
                  {s.label}
                </span>
              ))}
            </div>
          </div>

          <div className="no-drag flex items-center gap-1">
            <button
              type="button"
              onClick={() => window.installerBridge?.minimizeWindow()}
              aria-label="Minimize Installer"
              className="h-7 w-7 rounded hover:bg-studio-elevated text-studio-muted hover:text-studio-text flex items-center justify-center"
            >
              <Minus className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              disabled={step === "installing"}
              onClick={() => window.installerBridge?.closeWindow()}
              aria-label="Close Installer"
              className="h-7 w-7 rounded hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson flex items-center justify-center disabled:opacity-30"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </header>

        {/* Main Content Viewport */}
        <main className="flex-1 min-h-0 p-6 overflow-hidden">
          <AnimatePresence mode="wait">
            {step === "welcome" && (
              <StepWelcome
                tailscale={tailscale}
                checking={checkingTs}
                onRecheck={() => void runTailscaleCheck()}
                onDownloadTailscale={() => window.installerBridge?.openTailscaleDownload()}
                onNext={() => setStep("options")}
              />
            )}

            {step === "options" && (
              <StepOptions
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
              <StepInstalling percent={percent} stage={stage} logs={logs} />
            )}

            {step === "complete" && installResult && (
              <StepComplete
                result={installResult}
                onLaunch={() => {
                  if (installResult.executablePath) {
                    window.installerBridge?.launchStudioAndQuit(installResult.executablePath);
                  }
                }}
                onClose={() => window.installerBridge?.closeWindow()}
              />
            )}
          </AnimatePresence>
        </main>
      </div>
    </div>
  );
};
