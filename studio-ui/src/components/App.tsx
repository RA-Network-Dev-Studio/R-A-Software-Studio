import { motion } from "framer-motion";
import React, { useCallback, useEffect, useRef, useState } from "react";
import { useAuthVault } from "../hooks/useAuthVault";
import { useStudioEngine } from "../hooks/useStudioEngine";
import { useSystemTheme } from "../hooks/useSystemTheme";
import { I18nProvider, useI18n } from "../i18n/useI18n";
import { NavCategory, SettingsCategory } from "../types/studio";
import { playStudioChime } from "../utils/sound";
import { AuthGate } from "./AuthGate";
import { NavSidebar } from "./NavSidebar";
import { OnboardingTour } from "./OnboardingTour";
import { PeerPopoutToast } from "./PeerPopoutToast";
import { StudioToast, ToastContainer } from "./ToastContainer";
import { TopBar } from "./TopBar";
import { LiveSyncView } from "./views/LiveSyncView";
import { SettingsView } from "./views/SettingsView";
import { VoiceScreenView } from "./views/VoiceScreenView";
import { WorkspaceView } from "./views/WorkspaceView";

const ONBOARDING_STORAGE_KEY = "ra_studio_onboarding_done_v1";
const SOUND_STORAGE_KEY = "ra_studio_sound_enabled_v1";

const StudioShell: React.FC = () => {
  const { language, setLanguage, t } = useI18n();
  const { themeMode, setThemeMode, cycleTheme } = useSystemTheme();
  const auth = useAuthVault();

  const username = auth.status.identity?.username || "R&A User";
  const studio = useStudioEngine(username, themeMode, language);

  const [activeNav, setActiveNav] = useState<NavCategory>("workspace");
  const [settingsTab, setSettingsTab] = useState<SettingsCategory>("general");
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [tourOpen, setTourOpen] = useState(false);

  const [soundEnabled, setSoundEnabled] = useState<boolean>(() => {
    const saved = localStorage.getItem(SOUND_STORAGE_KEY);
    return saved !== "0";
  });
  const [toasts, setToasts] = useState<StudioToast[]>([]);

  const pushToast = useCallback(
    (title: string, variant: "info" | "success" | "error" = "info", detail?: string) => {
      const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      setToasts((prev) => [...prev.slice(-3), { id, title, detail, variant }]);
      if (soundEnabled) playStudioChime(variant);
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((item) => item.id !== id));
      }, 4200);
    },
    [soundEnabled]
  );

  const toggleSound = useCallback(() => {
    setSoundEnabled((prev) => {
      const next = !prev;
      localStorage.setItem(SOUND_STORAGE_KEY, next ? "1" : "0");
      if (next) playStudioChime("info");
      return next;
    });
  }, []);

  // Toast on Snapshot results
  const lastSnapTs = useRef<number>(0);
  useEffect(() => {
    if (studio.lastSnapshot && studio.lastSnapshot.timestamp !== lastSnapTs.current) {
      lastSnapTs.current = studio.lastSnapshot.timestamp;
      if (studio.lastSnapshot.success) {
        pushToast(t("toastSnapshotSaved"), "success", studio.lastSnapshot.fileName);
      } else {
        pushToast(studio.lastSnapshot.error || "Snapshot error", "error");
      }
    }
  }, [pushToast, studio.lastSnapshot, t]);

  // Chime when a real Tailscale peer comes online
  useEffect(() => {
    if (studio.popoutPeer && soundEnabled) {
      playStudioChime("info");
    }
  }, [soundEnabled, studio.popoutPeer]);

  // Trigger interactive onboarding automatically for first-time authenticated users
  useEffect(() => {
    if (auth.status.identity && !localStorage.getItem(ONBOARDING_STORAGE_KEY)) {
      const timer = window.setTimeout(() => setTourOpen(true), 350);
      return () => window.clearTimeout(timer);
    }
  }, [auth.status.identity]);

  const finishTour = useCallback(() => {
    localStorage.setItem(ONBOARDING_STORAGE_KEY, "1");
    setTourOpen(false);
    setActiveNav("workspace");
  }, []);

  const handleNavigate = useCallback((nav: NavCategory, tab?: SettingsCategory) => {
    setActiveNav(nav);
    if (tab) setSettingsTab(tab);
  }, []);

  if (auth.loading) {
    return <div className="w-screen h-screen bg-studio-canvas" />;
  }

  if (!auth.status.identity) {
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
      />

      <div className="flex-1 min-h-0 flex overflow-hidden">
        <NavSidebar
          activeNav={activeNav}
          onSelectNav={setActiveNav}
          collapsed={sidebarCollapsed}
          onToggleCollapse={() => setSidebarCollapsed((prev) => !prev)}
          username={username}
          connectedPeer={studio.connectedPeer}
          onLock={() => void auth.lock()}
        />

        {/* Persistent Mounted Views: Zero State Loss + <160ms GPU Transitions */}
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
              onUpsertCard={studio.upsertCard}
              onMoveCard={studio.moveCard}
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
              peers={studio.peers}
              connectedPeer={studio.connectedPeer}
              peerStatus={studio.peerStatus}
              voiceActive={studio.rtc.voiceActive}
              micMuted={studio.rtc.micMuted}
              isSharingScreen={studio.rtc.isSharingScreen}
              activeScreenStream={activeScreenStream}
              isLocalScreenPreview={isLocalScreenPreview}
              onRefreshPeers={studio.refreshPeers}
              onConnectPeer={(peer) => {
                studio.connectPeer(peer);
                pushToast(t("toastPeerConnected"), "success", peer.displayName || peer.hostName);
              }}
              onDisconnectPeer={() => {
                studio.disconnectPeer();
                pushToast(t("toastPeerDisconnected"), "info");
              }}
              onStartVoice={() => void studio.rtc.startVoice()}
              onStopVoice={studio.rtc.stopVoice}
              onToggleMic={studio.rtc.toggleMicMute}
              onToggleScreenShare={() => {
                if (studio.rtc.isSharingScreen) studio.rtc.stopScreenShare();
                else void studio.rtc.startScreenShare();
              }}
              onStopScreenShare={studio.rtc.stopScreenShare}
            />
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
              soundEnabled={soundEnabled}
              onToggleSound={toggleSound}
              onTestNotification={() => pushToast(t("testToastMessage"), "info")}
              username={username}
              selfIp={studio.selfPeer?.tailscaleIp}
              tailscaleConnected={studio.tailscaleConnected}
              pollIntervalMs={studio.pollIntervalMs}
              onChangePollInterval={studio.updatePollInterval}
              lowResourceMode={studio.lowResourceMode}
              onToggleLowResource={() => studio.setLowResourceMode((prev) => !prev)}
              onExportProfile={auth.exportProfile}
              onImportProfile={auth.importProfile}
              onLockAndSignOut={() => void auth.lock()}
              onReplayOnboarding={() => setTourOpen(true)}
            />
          </motion.div>
        </main>
      </div>

      {/* Real-Only Tailscale Peer Popout */}
      <PeerPopoutToast
        peer={studio.popoutPeer}
        onConnect={(peer) => {
          studio.connectPeer(peer);
          setActiveNav("comms");
          pushToast(t("toastPeerConnected"), "success", peer.displayName || peer.hostName);
        }}
        onDismiss={studio.dismissPopout}
      />

      {/* Studio Toast Notifications with Web Audio Chime */}
      <ToastContainer
        toasts={toasts}
        onDismiss={(id) => setToasts((prev) => prev.filter((item) => item.id !== id))}
      />

      {/* Interactive Spotlight Onboarding */}
      <OnboardingTour open={tourOpen} onSelectNav={setActiveNav} onFinish={finishTour} />
    </div>
  );
};

export const App: React.FC = () => (
  <I18nProvider>
    <StudioShell />
  </I18nProvider>
);
