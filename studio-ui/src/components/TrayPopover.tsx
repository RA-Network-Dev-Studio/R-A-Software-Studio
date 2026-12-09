import { motion } from "framer-motion";
import { Archive, ExternalLink, Mic, MicOff, Power, Radio, RotateCcw } from "lucide-react";
import React, { useEffect, useState } from "react";
import raLogo from "../assets/ra-logo.png";
import { useSystemTheme } from "../hooks/useSystemTheme";
import { TRANSLATIONS } from "../i18n/translations";
import { STUDIO_VERSION, TraySyncState } from "../types/studio";

const DEFAULT_TRAY_STATE: TraySyncState = {
  tailscaleConnected: false,
  engineOnline: false,
  selfHost: "local-studio",
  displayName: "R&A User",
  language: "he",
  themeMode: "system",
  selfIp: "Offline",
  connectedPeerHost: null,
  connectedPeerIp: null,
  micMuted: false,
  voiceActive: false,
  watchedFolder: null,
  lastSnapshotName: null,
};

export const TrayPopover: React.FC = () => {
  const [state, setState] = useState<TraySyncState>(DEFAULT_TRAY_STATE);
  const [animKey, setAnimKey] = useState(0);
  const [snapshotPulse, setSnapshotPulse] = useState(false);

  useSystemTheme(state.themeMode);

  useEffect(() => {
    document.documentElement.lang = state.language;
    document.documentElement.dir = state.language === "he" ? "rtl" : "ltr";
  }, [state.language]);

  useEffect(() => {
    const offState = window.studioBridge?.onTrayStateUpdate((nextState) => setState(nextState));
    const offShown = window.studioBridge?.onTrayShown((ts) => setAnimKey(ts));
    return () => {
      offState?.();
      offShown?.();
    };
  }, []);

  const tr = TRANSLATIONS[state.language] ?? TRANSLATIONS.en;

  const handleSnapshot = () => {
    setSnapshotPulse(true);
    window.studioBridge?.requestTrayAction("create-snapshot");
    window.setTimeout(() => setSnapshotPulse(false), 1200);
  };

  return (
    <div className="w-screen h-screen p-2 bg-transparent flex items-center justify-center">
      <motion.div
        key={animKey}
        initial={{ opacity: 0, y: 8, scale: 0.96 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
        className="w-full h-full rounded-xl bg-studio-canvas border border-studio-borderStrong shadow-2xl flex flex-col justify-between overflow-hidden"
      >
        <div className="px-3.5 py-3 border-b border-studio-border bg-studio-panel flex items-center justify-between">
          <div className="flex items-center gap-2">
            <img
              src={raLogo}
              alt="R&A Studio"
              className="w-5 h-5 rounded border border-studio-borderStrong object-cover"
            />
            <span className="text-[12px] font-semibold tracking-tight text-studio-text">
              {tr.appName}
            </span>
          </div>
          <span className="font-mono text-[9.5px] uppercase px-1.5 py-0.5 rounded bg-studio-surface border border-studio-borderStrong text-studio-accent">
            {STUDIO_VERSION}
          </span>
        </div>

        <div className="p-3.5 space-y-2.5 flex-1">
          <div className="p-2.5 rounded-lg bg-studio-surface border border-studio-border flex items-center justify-between">
            <div className="flex items-center gap-2 min-w-0">
              <Radio
                className={`w-4 h-4 shrink-0 ${
                  state.tailscaleConnected ? "text-studio-emerald" : "text-studio-crimson"
                }`}
              />
              <div className="min-w-0">
                <div className="text-[12px] font-semibold text-studio-text truncate">
                  {state.displayName}
                </div>
                <div className="font-mono text-[10px] text-studio-muted truncate">
                  {state.tailscaleConnected ? tr.tailscaleOnline : tr.tailscaleOffline}
                </div>
              </div>
            </div>
            <span
              className={`w-2 h-2 rounded-full shrink-0 ${
                state.tailscaleConnected ? "bg-studio-emerald" : "bg-studio-crimson"
              }`}
            />
          </div>

          <div className="p-2.5 rounded-lg bg-studio-surface/70 border border-studio-border">
            <div className="font-mono text-[9.5px] uppercase tracking-wider text-studio-subtle mb-0.5">
              {tr.trayActivePeer}
            </div>
            <div className="text-[12px] font-medium text-studio-text truncate">
              {state.connectedPeerHost || tr.trayNoPeer}
            </div>
          </div>

          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={() => window.studioBridge?.requestTrayAction("toggle-mic")}
              className={`py-2.5 rounded-lg border flex flex-col items-center justify-center gap-1 transition-colors ${
                state.micMuted
                  ? "bg-studio-crimson/15 border-studio-crimson/50 text-studio-crimson"
                  : "bg-studio-surface border-studio-border text-studio-text hover:border-studio-borderStrong"
              }`}
            >
              {state.micMuted ? <MicOff className="w-4 h-4" /> : <Mic className="w-4 h-4" />}
              <span className="text-[10.5px] font-medium">
                {state.micMuted ? tr.trayUnmuteMic : tr.trayMuteMic}
              </span>
            </button>

            <button
              type="button"
              onClick={handleSnapshot}
              className={`py-2.5 rounded-lg border flex flex-col items-center justify-center gap-1 transition-colors ${
                snapshotPulse
                  ? "bg-studio-emerald/15 border-studio-emerald/50 text-studio-emerald"
                  : "bg-studio-accent/15 border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25"
              }`}
            >
              <Archive className="w-4 h-4" />
              <span className="text-[10.5px] font-medium">
                {snapshotPulse ? tr.trayQueued : tr.traySnapshot}
              </span>
            </button>
          </div>
        </div>

        <div className="p-2.5 border-t border-studio-border bg-studio-panel space-y-1.5">
          <button
            type="button"
            onClick={() => window.studioBridge?.requestTrayAction("open-studio")}
            className="w-full h-8 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[11.5px] font-semibold flex items-center justify-center gap-1.5 transition-colors"
          >
            <ExternalLink className="w-3.5 h-3.5" />
            <span>{tr.trayOpenStudio}</span>
          </button>

          <div className="grid grid-cols-2 gap-1.5">
            <button
              type="button"
              onClick={() => window.studioBridge?.requestTrayAction("restart")}
              className="h-8 rounded-lg bg-studio-surface border border-studio-border text-[11px] font-medium text-studio-muted hover:border-studio-accent/50 hover:text-studio-text flex items-center justify-center gap-1.5 transition-colors"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              <span>{tr.trayRestart}</span>
            </button>

            <button
              type="button"
              onClick={() => window.studioBridge?.requestTrayAction("quit")}
              className="h-8 rounded-lg bg-studio-surface border border-studio-border text-[11px] font-medium text-studio-muted hover:bg-studio-crimson/15 hover:border-studio-crimson/40 hover:text-studio-crimson flex items-center justify-center gap-1.5 transition-colors"
            >
              <Power className="w-3.5 h-3.5" />
              <span>{tr.trayQuit}</span>
            </button>
          </div>
        </div>
      </motion.div>
    </div>
  );
};
