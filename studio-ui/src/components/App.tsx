import { motion } from "framer-motion";
import React, { useCallback, useEffect, useRef, useState } from "react";
import { useAuthVault } from "../hooks/useAuthVault";
import { useStudioEngine } from "../hooks/useStudioEngine";
import { useSystemTheme } from "../hooks/useSystemTheme";
import { I18nProvider, useI18n } from "../i18n/useI18n";
import {
  BoardCard,
  BoardColumnId,
  DiagnosticLogEntry,
  NavCategory,
  NotificationSettings,
  SettingsCategory,
} from "../types/studio";
import { playNotificationPreset } from "../utils/sound";
import { ActiveCallFloatingBar } from "./ActiveCallFloatingBar";
import { AuthGate } from "./AuthGate";
import { NavSidebar } from "./NavSidebar";
import { OnboardingProgress, OnboardingTour } from "./OnboardingTour";
import { PeerPopoutToast } from "./PeerPopoutToast";
import { StudioToast, ToastContainer } from "./ToastContainer";
import { TopBar } from "./TopBar";
import { LiveSyncView } from "./views/LiveSyncView";
import { SettingsView } from "./views/SettingsView";
import { VoiceScreenView } from "./views/VoiceScreenView";
import { CodeVaultView } from "./views/CodeVaultView";
import { DevUtilitiesView } from "./views/DevUtilitiesView";
import { DiagnosticsView } from "./views/DiagnosticsView";
import { SnapshotsTimelineView } from "./views/SnapshotsTimelineView";
import { WorkspaceView } from "./views/WorkspaceView";

const ONBOARDING_STORAGE_KEY = "ra_studio_onboarding_done_v2";
const NOTIF_SETTINGS_KEY = "ra_studio_notif_settings_v1";
const FLOATING_CALL_BAR_KEY = "ra_studio_show_floating_call_bar_v1";

const DEFAULT_NOTIF_SETTINGS: NotificationSettings = {
  position: "bottom-right",
  soundPreset: "cyber-chime",
  accentColor: "cyan",
};

function loadNotifSettings(): NotificationSettings {
  try {
    const raw = localStorage.getItem(NOTIF_SETTINGS_KEY);
    if (!raw) return DEFAULT_NOTIF_SETTINGS;
    return { ...DEFAULT_NOTIF_SETTINGS, ...JSON.parse(raw) };
  } catch {
    return DEFAULT_NOTIF_SETTINGS;
  }
}

const StudioShell: React.FC = () => {
  const { language, setLanguage, t } = useI18n();
  const { themeMode, setThemeMode, cycleTheme } = useSystemTheme();
  const auth = useAuthVault();

  const identity = auth.status.identity;
  const username = identity?.username || "R&A User";
  const studio = useStudioEngine(username, themeMode, language);

  const [activeNav, setActiveNav] = useState<NavCategory>("workspace");
  const [settingsTab, setSettingsTab] = useState<SettingsCategory>("general");
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);

  // Action-Driven Onboarding state
  const [tourOpen, setTourOpen] = useState(false);
  const [tourProgress, setTourProgress] = useState<OnboardingProgress>({
    createdCard: false,
    movedToInProgress: false,
    openedSearch: false,
  });

  // Floating Active Call Bar preference (persisted)
  const [showFloatingCallBar, setShowFloatingCallBar] = useState<boolean>(() => {
    try {
      const saved = localStorage.getItem(FLOATING_CALL_BAR_KEY);
      return saved === null ? true : saved === "1";
    } catch {
      return true;
    }
  });

  const toggleFloatingCallBar = useCallback(() => {
    setShowFloatingCallBar((prev) => {
      const next = !prev;
      try {
        localStorage.setItem(FLOATING_CALL_BAR_KEY, next ? "1" : "0");
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  }, []);

  // Live Diagnostics Activity Log
  const [diagnosticLogs, setDiagnosticLogs] = useState<DiagnosticLogEntry[]>(() => [
    {
      id: `log-boot-${Date.now()}`,
      level: "info",
      source: "System",
      message: "R&A Studio initialized",
      timestamp: Date.now(),
    },
  ]);

  const appendDiagLog = useCallback(
    (
      source: DiagnosticLogEntry["source"],
      level: DiagnosticLogEntry["level"],
      message: string
    ) => {
      setDiagnosticLogs((prev) => [
        {
          id: `log-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
          source,
          level,
          message,
          timestamp: Date.now(),
        },
        ...prev.slice(0, 99),
      ]);
    },
    []
  );

  // External Desktop Notification Settings
  const [notifSettings, setNotifSettings] = useState<NotificationSettings>(() => loadNotifSettings());
  const [browserFallbackToasts, setBrowserFallbackToasts] = useState<StudioToast[]>([]);

  const updateNotifSettings = useCallback((patch: Partial<NotificationSettings>) => {
    setNotifSettings((prev) => {
      const next = { ...prev, ...patch };
      try {
        localStorage.setItem(NOTIF_SETTINGS_KEY, JSON.stringify(next));
      } catch {
        // Ignore storage errors
      }
      return next;
    });
  }, []);

  const pushDesktopAlert = useCallback(
    (title: string, detail?: string, variant: "info" | "success" | "error" = "info") => {
      const id = `hud-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;

      if (window.studioBridge) {
        window.studioBridge.pushDesktopNotification({
          id,
          title,
          detail,
          variant,
          position: notifSettings.position,
          accentColor: notifSettings.accentColor,
          soundPreset: notifSettings.soundPreset,
          language,
          durationMs: 4800,
        });
        return;
      }

      // Browser-only fallback when running `vite` outside Electron
      setBrowserFallbackToasts((prev) => [...prev.slice(-2), { id, title, detail, variant }]);
      playNotificationPreset(notifSettings.soundPreset);
      window.setTimeout(() => {
        setBrowserFallbackToasts((prev) => prev.filter((item) => item.id !== id));
      }, 4500);
    },
    [language, notifSettings]
  );

  useEffect(() => {
    appendDiagLog(
      "Engine",
      studio.engineOnline ? "success" : "warn",
      studio.engineOnline ? "Connected to local Studio Engine (:8765)" : "Studio Engine disconnected"
    );
  }, [appendDiagLog, studio.engineOnline]);

  useEffect(() => {
    appendDiagLog(
      "Tailscale",
      studio.tailscaleConnected ? "success" : "warn",
      studio.tailscaleConnected
        ? `Tailscale mesh active (${studio.selfPeer?.tailscaleIp || "online"})`
        : "Tailscale mesh offline"
    );
  }, [appendDiagLog, studio.selfPeer?.tailscaleIp, studio.tailscaleConnected]);

  const lastConflictTs = useRef<number>(0);
  useEffect(() => {
    const latest = studio.syncConflicts[0];
    if (!latest || latest.detectedAt === lastConflictTs.current) return;
    lastConflictTs.current = latest.detectedAt;
    pushDesktopAlert("Sync conflict — local file preserved", latest.relativePath + " · remote changes from " + latest.originHost + " were not applied.", "error");
  }, [pushDesktopAlert, studio.syncConflicts]);

  // Desktop notification on Snapshot results
  const lastSnapTs = useRef<number>(0);
  useEffect(() => {
    if (studio.lastSnapshot && studio.lastSnapshot.timestamp !== lastSnapTs.current) {
      lastSnapTs.current = studio.lastSnapshot.timestamp;
      if (studio.lastSnapshot.success) {
        pushDesktopAlert(t("toastSnapshotSaved"), studio.lastSnapshot.fileName, "success");
      } else {
        pushDesktopAlert(studio.lastSnapshot.error || "Snapshot error", undefined, "error");
      }
    }
  }, [pushDesktopAlert, studio.lastSnapshot, t]);

  // Desktop notification when a real Tailscale teammate comes online
  useEffect(() => {
    if (studio.popoutPeer) {
      pushDesktopAlert(
        t("peerOnlineTitle"),
        `${studio.popoutPeer.displayName || studio.popoutPeer.hostName} · ${studio.popoutPeer.tailscaleIp}`,
        "info"
      );
    }
  }, [pushDesktopAlert, studio.popoutPeer, t]);

  // Trigger interactive onboarding for first-time authenticated users
  useEffect(() => {
    if (identity && !localStorage.getItem(ONBOARDING_STORAGE_KEY)) {
      const timer = window.setTimeout(() => {
        setTourProgress({ createdCard: false, movedToInProgress: false, openedSearch: false });
        setTourOpen(true);
      }, 350);
      return () => window.clearTimeout(timer);
    }
  }, [identity]);

  const finishTour = useCallback(() => {
    localStorage.setItem(ONBOARDING_STORAGE_KEY, "1");
    setTourOpen(false);
    setActiveNav("workspace");
  }, []);

  const replayTour = useCallback(() => {
    setTourProgress({ createdCard: false, movedToInProgress: false, openedSearch: false });
    setActiveNav("workspace");
    setTourOpen(true);
  }, []);

  const handleUpsertCard = useCallback(
    (card: BoardCard) => {
      studio.upsertCard(card);
      if (tourOpen) {
        setTourProgress((prev) => ({ ...prev, createdCard: true }));
      }
    },
    [studio, tourOpen]
  );

  const handleMoveCard = useCallback(
    (cardId: string, targetColumn: BoardColumnId) => {
      studio.moveCard(cardId, targetColumn);
      if (tourOpen && targetColumn === "in_progress") {
        setTourProgress((prev) => ({ ...prev, movedToInProgress: true }));
      }
    },
    [studio, tourOpen]
  );

  const handleSearchOpened = useCallback(() => {
    if (tourOpen) {
      setTourProgress((prev) => ({ ...prev, openedSearch: true }));
    }
  }, [tourOpen]);

  const handleNavigate = useCallback((nav: NavCategory, tab?: SettingsCategory) => {
    setActiveNav(nav);
    if (tab) setSettingsTab(tab);
  }, []);

  if (auth.loading) {
    return <div className="w-screen h-screen bg-studio-canvas" />;
  }

  if (!identity) {
    return (
      <AuthGate
        status={auth.status}
        onRegister={auth.register}
        onLogin={auth.login}
        onImportProfile={auth.importProfile}
      />
    );
  }

  const activeScreenStream = studio.rtc.remoteScreenStream || studio.rtc.localScreenPreview;
  const isLocalScreenPreview = !studio.rtc.remoteScreenStream && Boolean(studio.rtc.localScreenPreview);

  const viewClass = (nav: NavCategory) =>
    `absolute inset-0 w-full h-full ${activeNav === nav ? "z-10 pointer-events-auto" : "z-0 pointer-events-none"}`;

  return (
    <div className="w-screen h-screen bg-studio-canvas studio-ambient-bg text-studio-text flex flex-col overflow-hidden">
      <TopBar
        engineOnline={studio.engineOnline}
        tailscaleConnected={studio.tailscaleConnected}
        cards={studio.cards}
        activities={studio.activities}
        onNavigate={handleNavigate}
        onCreateSnapshot={studio.createSnapshot}
        onToggleMic={studio.rtc.toggleMicMute}
        onCycleTheme={cycleTheme}
        onToggleLanguage={() => setLanguage(language === "he" ? "en" : "he")}
        onLockStudio={() => void auth.lock()}
        onSearchOpened={handleSearchOpened}
      />

      <div className="flex-1 min-h-0 flex overflow-hidden">
        <NavSidebar
          activeNav={activeNav}
          onSelectNav={setActiveNav}
          collapsed={sidebarCollapsed}
          onToggleCollapse={() => setSidebarCollapsed((prev) => !prev)}
          username={username}
          avatarDataUrl={identity.avatarDataUrl}
          connectedPeer={studio.connectedPeer}
          onLock={() => void auth.lock()}
        />

        {/* Persistent Mounted Views */}
        <main className="flex-1 min-w-0 overflow-hidden relative">
          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "workspace" ? 1 : 0, y: activeNav === "workspace" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "workspace"}
            className={viewClass("workspace")}
          >
            <WorkspaceView
              cards={studio.cards}
              messages={studio.chatMessages}
              username={username}
              onUpsertCard={handleUpsertCard}
              onMoveCard={handleMoveCard}
              onDeleteCard={studio.deleteCard}
              onSendMessage={studio.sendChatMessage}
            />
          </motion.div>

          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "sync" ? 1 : 0, y: activeNav === "sync" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "sync"}
            className={viewClass("sync")}
          >
            <LiveSyncView
              watchedFolder={studio.watchedFolder}
              lastSnapshot={studio.lastSnapshot}
              activities={studio.activities}
              onSelectFolder={() => void studio.selectWatchedFolder()}
              onCreateSnapshot={studio.createSnapshot}
            />
          </motion.div>

          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "comms" ? 1 : 0, y: activeNav === "comms" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "comms"}
            className={viewClass("comms")}
          >
            <VoiceScreenView
              username={username}
              avatarDataUrl={identity.avatarDataUrl}
              tailscaleConnected={studio.tailscaleConnected}
              onOpenNetworkSettings={() => handleNavigate("settings", "network")}
              peers={studio.peers}
              connectedPeer={studio.connectedPeer}
              peerStatus={studio.peerStatus}
              voiceActive={studio.rtc.voiceActive}
              callStartedAt={studio.rtc.callStartedAt}
              localSpeaking={studio.rtc.localSpeaking}
              micMuted={studio.rtc.micMuted}
              deafened={studio.rtc.deafened}
              isSharingScreen={studio.rtc.isSharingScreen}
              activeScreenStream={activeScreenStream}
              isLocalScreenPreview={isLocalScreenPreview}
              cameraActive={studio.rtc.cameraActive}
              activeCameraStream={studio.rtc.remoteCameraStream || studio.rtc.localCameraPreview}
              isLocalCameraPreview={!studio.rtc.remoteCameraStream && Boolean(studio.rtc.localCameraPreview)}
              onRefreshPeers={studio.refreshPeers}
              onConnectPeer={(peer) => {
                studio.connectPeer(peer);
                pushDesktopAlert(t("toastPeerConnected"), peer.displayName || peer.hostName, "success");
              }}
              onDisconnectPeer={() => {
                studio.disconnectPeer();
                pushDesktopAlert(t("toastPeerDisconnected"), undefined, "info");
              }}
              onStartVoice={() => void studio.rtc.startVoice()}
              onStopVoice={studio.rtc.stopVoice}
              onToggleMic={studio.rtc.toggleMicMute}
              onToggleDeafen={studio.rtc.toggleDeafen}
              onStartScreenShare={(sourceId) => void studio.rtc.startScreenShare(sourceId)}
              onStopScreenShare={studio.rtc.stopScreenShare}
              onToggleCamera={() => void (studio.rtc.cameraActive ? studio.rtc.stopCamera() : studio.rtc.startCamera())}
              onToggleCamera={() => void (studio.rtc.cameraActive ? studio.rtc.stopCamera() : studio.rtc.startCamera())}
            />
          </motion.div>

          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "vault" ? 1 : 0, y: activeNav === "vault" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "vault"}
            className={viewClass("vault")}
          >
            <CodeVaultView
              snippets={studio.vaultSnippets}
              username={username}
              onUpsertSnippet={studio.upsertVaultSnippet}
              onDeleteSnippet={studio.deleteVaultSnippet}
            />
          </motion.div>

          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "timeline" ? 1 : 0, y: activeNav === "timeline" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "timeline"}
            className={viewClass("timeline")}
          >
            <SnapshotsTimelineView
              watchedFolder={studio.watchedFolder}
              snapshots={studio.snapshotHistory}
              onCreateSnapshot={studio.createSnapshot}
              onUpdateNote={studio.updateSnapshotNote}
              onRestoreVersion={(snap) => {
                if (snap.filePath) void window.studioBridge?.showItemInFolder(snap.filePath);
                pushDesktopAlert(t("timelineRestoreReadyTitle"), snap.fileName, "info");
              }}
            />
          </motion.div>

          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "devtools" ? 1 : 0, y: activeNav === "devtools" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "devtools"}
            className={viewClass("devtools")}
          >
            <DevUtilitiesView />
          </motion.div>

          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "settings" ? 1 : 0, y: activeNav === "settings" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "settings"}
            className={viewClass("settings")}
          >
            <SettingsView
              activeTab={settingsTab}
              onSelectTab={setSettingsTab}
              themeMode={themeMode}
              onSetThemeMode={setThemeMode}
              notifSettings={notifSettings}
              onUpdateNotifSettings={updateNotifSettings}
              onSendTestNotification={() =>
                pushDesktopAlert(t("testToastTitle"), t("testToastMessage"), "info")
              }
              identity={identity}
              onUpdateProfile={auth.updateProfile}
              onChangePassword={auth.changePassword}
              onDeleteProfile={auth.deleteProfile}
              selfIp={studio.selfPeer?.tailscaleIp}
              tailscaleConnected={studio.tailscaleConnected}
              pollIntervalMs={studio.pollIntervalMs}
              onChangePollInterval={studio.updatePollInterval}
              lowResourceMode={studio.lowResourceMode}
              onToggleLowResource={() => studio.setLowResourceMode((prev) => !prev)}
              onExportProfile={auth.exportProfile}
              onImportProfile={auth.importProfile}
              onLockAndSignOut={() => void auth.lock()}
              showFloatingCallBar={showFloatingCallBar}
              onToggleFloatingCallBar={toggleFloatingCallBar}
              onReplayOnboarding={replayTour}
            />
          </motion.div>

          <motion.div
            initial={false}
            animate={{ opacity: activeNav === "diagnostics" ? 1 : 0, y: activeNav === "diagnostics" ? 0 : 6 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            aria-hidden={activeNav !== "diagnostics"}
            className={viewClass("diagnostics")}
          >
            <DiagnosticsView
              engineOnline={studio.engineOnline}
              tailscaleConnected={studio.tailscaleConnected}
              voiceActive={studio.rtc.voiceActive}
              selfIp={studio.selfPeer?.tailscaleIp}
              watchedFolder={studio.watchedFolder}
              logs={diagnosticLogs}
              onClearLogs={() => setDiagnosticLogs([])}
              onCacheCleared={() =>
                appendDiagLog("System", "success", "Application cache cleared by user")
              }
            />
          </motion.div>
        </main>
      </div>

      {/* Real-Only Tailscale Peer Action Banner */}
      <PeerPopoutToast
        peer={studio.popoutPeer}
        onConnect={(peer) => {
          studio.connectPeer(peer);
          setActiveNav("comms");
          pushDesktopAlert(t("toastPeerConnected"), peer.displayName || peer.hostName, "success");
        }}
        onDismiss={studio.dismissPopout}
      />

      {/* Fallback toast container only when running outside Electron */}
      {!window.studioBridge && (
        <ToastContainer
          toasts={browserFallbackToasts}
          onDismiss={(id) => setBrowserFallbackToasts((prev) => prev.filter((item) => item.id !== id))}
        />
      )}

      {/* Draggable Floating Active Call Bar (Visible only outside Voice & Screen) */}
      <ActiveCallFloatingBar
        visible={showFloatingCallBar && studio.rtc.voiceActive && activeNav !== "comms"}
        callStartedAt={studio.rtc.callStartedAt}
        username={username}
        avatarDataUrl={identity.avatarDataUrl}
        connectedPeer={studio.connectedPeer}
        localSpeaking={studio.rtc.localSpeaking}
        micMuted={studio.rtc.micMuted}
        deafened={studio.rtc.deafened}
        onToggleMic={studio.rtc.toggleMicMute}
        onToggleDeafen={studio.rtc.toggleDeafen}
        onReturnToCall={() => setActiveNav("comms")}
        onHangup={studio.rtc.stopVoice}
      />

      {/* Action-Driven Interactive Onboarding */}
      <OnboardingTour
        open={tourOpen}
        progress={tourProgress}
        onSelectNav={setActiveNav}
        onStepCompleteSound={() => playNotificationPreset(notifSettings.soundPreset)}
        onFinish={finishTour}
      />
    </div>
  );
};

export const App: React.FC = () => (
  <I18nProvider>
    <StudioShell />
  </I18nProvider>
);
