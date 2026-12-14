import { motion } from "framer-motion";
import {
  Activity,
  CheckCircle2,
  FileDown,
  Cpu,
  Headphones,
  Radio,
  RefreshCw,
  Server,
  Trash2,
} from "lucide-react";
import React, { useCallback, useEffect, useRef, useState } from "react";
import { useI18n } from "../../i18n/useI18n";
import { DiagnosticLogEntry } from "../../types/studio";

interface GoCoreHealth {
  service: string;
  version: string;
  uptimeSeconds: number;
  memoryAllocMB: number;
  memorySysMB: number;
  goroutines: number;
  watchedFolder: string;
  tailscaleReady: boolean;
  peerCount: number;
  connectedClients: number;
}

interface DiagnosticsViewProps {
  active: boolean;
  engineOnline: boolean;
  tailscaleConnected: boolean;
  voiceActive: boolean;
  selfIp?: string;
  watchedFolder: string | null;
  logs: DiagnosticLogEntry[];
  onClearLogs: () => void;
  onCacheCleared: () => void;
}

export const DiagnosticsView: React.FC<DiagnosticsViewProps> = React.memo(
  ({
    active,
    engineOnline,
    tailscaleConnected,
    voiceActive,
    selfIp,
    watchedFolder,
    logs,
    onClearLogs,
    onCacheCleared,
  }) => {
    const { t } = useI18n();
    const [goHealth, setGoHealth] = useState<GoCoreHealth | null>(null);
    const [checking, setChecking] = useState(false);
    const [cacheMsg, setCacheMsg] = useState<string | null>(null);
    const [resourceMetrics, setResourceMetrics] = useState<{cpuPercent:number;appMemoryMB:number;totalMemoryMB:number;freeMemoryMB:number;processCount:number;capturedAt:number} | null>(null);

    useEffect(() => {
      if (!active || !window.studioBridge?.getResourceMetrics) return;
      let alive = true;
      const refresh = async () => {
        try { const metrics = await window.studioBridge!.getResourceMetrics(); if (alive) setResourceMetrics(metrics); }
        catch { if (alive) setResourceMetrics(null); }
      };
      void refresh();
      const interval = window.setInterval(() => void refresh(), 3000);
      return () => { alive = false; window.clearInterval(interval); };
    }, [active]);

    const healthRequest = useRef<AbortController | null>(null);
    const fetchGoHealth = useCallback(async () => {
      if (!active || document.hidden || healthRequest.current) return;
      const controller = new AbortController();
      healthRequest.current = controller;
      setChecking(true);
      const timer = window.setTimeout(() => controller.abort(), 1400);
      try {
        const res = await fetch("http://127.0.0.1:8766/health", { signal: controller.signal });
        const health = res.ok ? (await res.json()) as GoCoreHealth : null;
        if (healthRequest.current === controller) setGoHealth(health);
      } catch {
        if (healthRequest.current === controller) setGoHealth(null);
      } finally {
        window.clearTimeout(timer);
        if (healthRequest.current === controller) {
          healthRequest.current = null;
          setChecking(false);
        }
      }
    }, [active]);

    useEffect(() => {
      if (!active) return;
      const stopRequest = () => {
        healthRequest.current?.abort();
        healthRequest.current = null;
        setChecking(false);
      };
      const refreshWhenVisible = () => {
        if (document.hidden) stopRequest();
        else void fetchGoHealth();
      };
      refreshWhenVisible();
      const interval = window.setInterval(refreshWhenVisible, 6000);
      document.addEventListener("visibilitychange", refreshWhenVisible);
      return () => {
        window.clearInterval(interval);
        document.removeEventListener("visibilitychange", refreshWhenVisible);
        stopRequest();
      };
    }, [active, fetchGoHealth]);

    const handleClearCache = async () => {
      try {
        await window.studioBridge?.clearAppCache();
      } catch {
        // Non-fatal outside Electron
      }
      onCacheCleared();
      setCacheMsg(t("diagCacheCleared"));
      window.setTimeout(() => setCacheMsg(null), 3200);
    };

    const levelColor = (level: DiagnosticLogEntry["level"]) => {
      if (level === "success") return "text-studio-emerald";
      if (level === "warn") return "text-studio-amber";
      if (level === "error") return "text-studio-crimson";
      return "text-studio-accent";
    };

    return (
      <div className="h-full overflow-y-auto p-6 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-[18px] font-semibold text-studio-text">{t("diagTitle")}</h1>
            <p className="text-[13px] text-studio-muted mt-0.5">{t("diagSubtitle")}</p>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void fetchGoHealth()}
              disabled={checking}
              className="h-9 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 text-[12.5px] font-medium text-studio-text flex items-center gap-1.5 transition-colors disabled:opacity-50"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${checking ? "animate-spin" : ""}`} />
              <span>{t("diagRefreshHealth")}</span>
            </button>

            <button type="button" onClick={() => {
              const report = {
                product: "R&A Studio",
                generatedAt: new Date().toISOString(),
                version: window.studioBridge ? "desktop" : "browser",
                status: { engineOnline, tailscaleConnected, voiceActive, selfIp: selfIp || null, watchedFolder },
                goCore: goHealth,
                logs: logs.slice(0, 1000),
                userAgent: navigator.userAgent,
              };
              const blob = new Blob([JSON.stringify(report, null, 2)], { type: "application/json" });
              const url = URL.createObjectURL(blob);
              const link = document.createElement("a");
              link.href = url;
              link.download = `ra-studio-diagnostic-${new Date().toISOString().replace(/[:.]/g, "-")}.json`;
              link.click();
              URL.revokeObjectURL(url);
            }} className="h-9 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 text-[12.5px] font-medium text-studio-text flex items-center gap-1.5">
              <FileDown className="w-3.5 h-3.5"/><span>One-Click Report</span>
            </button>

            <button
              type="button"
              onClick={() => void handleClearCache()}
              className="h-9 px-3.5 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12.5px] font-semibold flex items-center gap-1.5 transition-colors"
            >
              <Trash2 className="w-3.5 h-3.5" />
              <span>{t("diagClearCacheBtn")}</span>
            </button>
          </div>
        </div>

        {cacheMsg && (
          <motion.div
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            className="px-4 py-2.5 rounded-xl bg-studio-emerald/10 border border-studio-emerald/35 text-[12.5px] text-studio-emerald flex items-center gap-2"
          >
            <CheckCircle2 className="w-4 h-4 shrink-0" />
            <span>{cacheMsg}</span>
          </motion.div>
        )}

        <section className="rounded-2xl glass-panel p-4 space-y-3">
          <div className="flex items-center gap-2 text-[13px] font-semibold text-studio-text"><Activity className="w-4 h-4 text-studio-accent"/>Resource Monitor</div>
          {resourceMetrics ? <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
            <div><div className="text-[10px] text-studio-muted">Studio CPU</div><div className="text-lg font-semibold text-studio-text tabular-nums">{resourceMetrics.cpuPercent.toFixed(1)}%</div></div>
            <div><div className="text-[10px] text-studio-muted">Studio RAM</div><div className="text-lg font-semibold text-studio-text tabular-nums">{resourceMetrics.appMemoryMB} MB</div></div>
            <div><div className="text-[10px] text-studio-muted">System RAM</div><div className="text-lg font-semibold text-studio-text tabular-nums">{Math.round((resourceMetrics.totalMemoryMB-resourceMetrics.freeMemoryMB)/resourceMetrics.totalMemoryMB*100)}%</div></div>
            <div><div className="text-[10px] text-studio-muted">Network</div><div className="text-lg font-semibold text-studio-text">{navigator.onLine ? "Online" : "Offline"}</div></div>
          </div> : <p className="text-xs text-studio-muted">Resource metrics are available in the installed desktop application.</p>}
          <p className="text-[10px] text-studio-subtle">CPU and memory are sampled from Electron processes; network shows connectivity state, not bandwidth throughput.</p>
        </section>

        {/* Live Service Status Cards */}
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3.5">
          {/* Studio Engine */}
          <div className="p-4 rounded-2xl glass-panel space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-[12.5px] font-medium text-studio-muted">
                <Server className="w-4 h-4 text-studio-accent" />
                <span>{t("diagEngineLabel")}</span>
              </div>
              <span
                className={`w-2 h-2 rounded-full ${
                  engineOnline ? "bg-studio-emerald" : "bg-studio-crimson"
                }`}
              />
            </div>
            <div className="text-[15px] font-semibold text-studio-text">
              {engineOnline ? t("diagActive") : t("diagDisconnected")}
            </div>
            <div className="font-mono text-[11px] text-studio-subtle ltr-isolate">
              ws://127.0.0.1:8765
            </div>
          </div>

          {/* Go Core Sidecar */}
          <div className="p-4 rounded-2xl glass-panel space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-[12.5px] font-medium text-studio-muted">
                <Cpu className="w-4 h-4 text-studio-accent" />
                <span>{t("diagGoCoreLabel")}</span>
              </div>
              <span
                className={`w-2 h-2 rounded-full ${
                  goHealth ? "bg-studio-emerald" : "bg-studio-amber"
                }`}
              />
            </div>
            <div className="text-[15px] font-semibold text-studio-text">
              {goHealth ? t("diagActive") : t("diagStandby")}
            </div>
            <div className="font-mono text-[11px] text-studio-subtle ltr-isolate">
              {goHealth
                ? `${t("diagMemoryLabel")}: ${goHealth.memoryAllocMB.toFixed(1)} MB · ${t(
                    "diagGoroutinesLabel"
                  )}: ${goHealth.goroutines}`
                : "127.0.0.1:8766 (ra-core.exe)"}
            </div>
          </div>

          {/* Tailscale Mesh */}
          <div className="p-4 rounded-2xl glass-panel space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-[12.5px] font-medium text-studio-muted">
                <Radio className="w-4 h-4 text-studio-accent" />
                <span>{t("diagTailscaleLabel")}</span>
              </div>
              <span
                className={`w-2 h-2 rounded-full ${
                  tailscaleConnected ? "bg-studio-emerald" : "bg-studio-subtle"
                }`}
              />
            </div>
            <div className="text-[15px] font-semibold text-studio-text">
              {tailscaleConnected ? t("statusOnline") : t("statusOffline")}
            </div>
            <div className="font-mono text-[11px] text-studio-subtle truncate ltr-isolate">
              {selfIp || "—"}
            </div>
          </div>

          {/* Voice Channel */}
          <div className="p-4 rounded-2xl glass-panel space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-[12.5px] font-medium text-studio-muted">
                <Headphones className="w-4 h-4 text-studio-accent" />
                <span>{t("diagVoiceLabel")}</span>
              </div>
              <span
                className={`w-2 h-2 rounded-full ${
                  voiceActive ? "bg-studio-emerald" : "bg-studio-subtle"
                }`}
              />
            </div>
            <div className="text-[15px] font-semibold text-studio-text">
              {voiceActive ? t("callLiveStatus") : t("diagStandby")}
            </div>
            <div className="font-mono text-[11px] text-studio-subtle truncate ltr-isolate">
              {watchedFolder || "WebRTC P2P"}
            </div>
          </div>
        </div>

        {/* Live Connection & Activity Log */}
        <div className="rounded-2xl glass-panel overflow-hidden">
          <div className="px-4 py-3 border-b border-white/10 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Activity className="w-4 h-4 text-studio-accent" />
              <span className="text-[13.5px] font-semibold text-studio-text">
                {t("diagLiveLogsTitle")}
              </span>
              <span className="font-mono text-[10.5px] px-1.5 py-0.5 rounded bg-studio-accent/15 text-studio-accent tabular-nums">
                {logs.length}
              </span>
            </div>

            {logs.length > 0 && (
              <button
                type="button"
                onClick={onClearLogs}
                className="h-7 px-2.5 rounded-lg glass-card hover:border-studio-crimson/40 text-[11.5px] text-studio-muted hover:text-studio-crimson transition-colors"
              >
                {t("diagClearLogsBtn")}
              </button>
            )}
          </div>

          <div className="p-3 max-h-[380px] overflow-y-auto font-mono text-[11.5px] space-y-1.5">
            {logs.length === 0 ? (
              <div className="py-10 text-center font-sans text-[12.5px] text-studio-muted">
                {t("diagNoLogs")}
              </div>
            ) : (
              logs.map((entry) => (
                <div
                  key={entry.id}
                  className="px-3 py-2 rounded-lg bg-white/[0.02] border border-white/[0.05] flex items-center justify-between gap-3"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <span className="text-studio-subtle shrink-0 tabular-nums ltr-isolate">
                      {new Date(entry.timestamp).toLocaleTimeString([], {
                        hour: "2-digit",
                        minute: "2-digit",
                        second: "2-digit",
                      })}
                    </span>
                    <span
                      className={`px-1.5 py-0.5 rounded bg-white/[0.04] text-[10px] font-semibold shrink-0 ltr-isolate ${levelColor(
                        entry.level
                      )}`}
                    >
                      {entry.source}
                    </span>
                    <span className="text-studio-text truncate font-sans text-[12.5px]">
                      {entry.message}
                    </span>
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    );
  }
);
