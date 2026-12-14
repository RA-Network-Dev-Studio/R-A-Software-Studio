import {
  AlertTriangle,\n  ShieldBan,
  HeadphoneOff,
  Headphones,
  Mic,
  MicOff,
  MonitorUp,
  Phone,
  PhoneOff,
  Radio,
  RefreshCw,
  Unplug,
  Video,
  VideoOff,
} from "lucide-react";
import React, { useEffect, useState } from "react";
import { useI18n } from "../../i18n/useI18n";
import type { useCallCamera } from "../../hooks/useCallCamera";
import { CallCameraVideo, cameraLabels } from "../CallCameraVideo";
import { PeerConnectionStatus, PeerInfo } from "../../types/studio";
import { ScreenPickerModal, ScreenSourceItem } from "../ScreenPickerModal";
import { ScreenShareStage } from "../ScreenShareStage";

interface VoiceScreenViewProps {
  active: boolean;
  camera: ReturnType<typeof useCallCamera>;
  cameraAvailable: boolean;
  username: string;
  avatarDataUrl?: string | null;
  tailscaleConnected: boolean;
  onOpenNetworkSettings: () => void;
  peers: PeerInfo[];
  connectedPeer: PeerInfo | null;
  peerStatus: PeerConnectionStatus;
  voiceActive: boolean;
  callStartedAt: number | null;
  localSpeaking: boolean;
  micMuted: boolean;
  deafened: boolean;
  isSharingScreen: boolean;
  activeScreenStream: MediaStream | null;
  isLocalScreenPreview: boolean;
  onRefreshPeers: () => void;
  onConnectPeer: (peer: PeerInfo) => void;
  onDisconnectPeer: () => void;
  onStartVoice: () => void;
  onStopVoice: () => void;
  onToggleMic: () => void;
  onToggleDeafen: () => void;
  onStartScreenShare: (sourceId?: string) => void;
  onStopScreenShare: () => void;
}

function formatCallTime(startedAt: number | null, now: number): string {
  if (!startedAt) return "00:00";
  const sec = Math.max(0, Math.floor((now - startedAt) / 1000));
  return `${String(Math.floor(sec / 60)).padStart(2, "0")}:${String(sec % 60).padStart(2, "0")}`;
}

export const VoiceScreenView: React.FC<VoiceScreenViewProps> = React.memo(
  ({
    active,
    camera,
    cameraAvailable,
    username,
    avatarDataUrl,
    tailscaleConnected,
    onOpenNetworkSettings,
    peers,
    connectedPeer,
    peerStatus,
    voiceActive,
    callStartedAt,
    localSpeaking,
    micMuted,
    deafened,
    isSharingScreen,
    activeScreenStream,
    isLocalScreenPreview,
    onRefreshPeers,
    onConnectPeer,
    onDisconnectPeer,
    onStartVoice,
    onStopVoice,
    onToggleMic,
    onToggleDeafen,
    onStartScreenShare,
    onStopScreenShare,
  }) => {
    const { language, t } = useI18n();
    const video = cameraLabels[language];
    const cameraButtonLabel = camera.starting ? video.busy : camera.localStream ? video.stop : video.start;
    const [pickerOpen, setPickerOpen] = useState(false);
    const [loadingSources, setLoadingSources] = useState(false);
    const [screenSources, setScreenSources] = useState<ScreenSourceItem[]>([]);
    const [now, setNow] = useState(Date.now());
    const [blockedPeers, setBlockedPeers] = useState<string[]>(() => { try { return JSON.parse(localStorage.getItem("ra_studio_blocked_peers_v1") || "[]") as string[]; } catch { return []; } });
    const toggleBlockedPeer = (peerId: string) => setBlockedPeers((previous) => { const next = previous.includes(peerId) ? previous.filter((id)=>id!==peerId) : [...previous,peerId]; try { localStorage.setItem("ra_studio_blocked_peers_v1",JSON.stringify(next)); } catch {} return next; });

    useEffect(() => {
      if (!voiceActive || !callStartedAt) return;
      setNow(Date.now());
      const timer = window.setInterval(() => setNow(Date.now()), 1000);
      return () => window.clearInterval(timer);
    }, [callStartedAt, voiceActive]);

    const handleScreenShareClick = async () => {
      if (!voiceActive) return;
      if (isSharingScreen) {
        onStopScreenShare();
        return;
      }

      if (window.studioBridge) {
        setPickerOpen(true);
        setLoadingSources(true);
        try {
          const sources = await window.studioBridge.getScreenSources();
          setScreenSources(sources);
        } finally {
          setLoadingSources(false);
        }
      } else {
        onStartScreenShare();
      }
    };

    const peerDisplayName = connectedPeer?.displayName || connectedPeer?.hostName || "";

    return (
      <div className="h-full flex flex-col overflow-hidden relative">
        <section className="mx-5 mt-4 rounded-2xl glass-panel p-4 space-y-3">
          <div className="flex items-center justify-between gap-3"><div><h2 className="text-sm font-semibold text-studio-text">Device Management</h2><p className="text-[11px] text-studio-muted">מכשירים שהתגלו ברשת וניהול חסימה מקומית במחשב זה.</p></div><button type="button" onClick={onRefreshPeers} className="px-3 py-1.5 rounded-lg glass-card text-[11px] text-studio-text">רענון</button></div>
          {peers.length===0 ? <p className="text-xs text-studio-muted">לא נמצאו מכשירים.</p> : peers.map((peer)=> {
            const blocked=blockedPeers.includes(peer.id); const connected=connectedPeer?.id===peer.id;
            return <div key={peer.id} className="flex flex-wrap items-center justify-between gap-2 border-t border-white/10 pt-2">
              <div className="min-w-0"><div className="text-xs font-medium text-studio-text truncate">{peer.displayName||peer.hostName}</div><div className="text-[10px] text-studio-muted font-mono">{peer.tailscaleIp} · {peer.online?"Online":"Offline"}</div></div>
              <div className="flex items-center gap-2">{connected && <button type="button" onClick={onDisconnectPeer} className="px-2.5 py-1.5 rounded-lg glass-card text-[10px] text-studio-text">Disconnect</button>}<button type="button" onClick={()=>toggleBlockedPeer(peer.id)} className={`px-2.5 py-1.5 rounded-lg text-[10px] flex items-center gap-1 ${blocked?"bg-rose-500/15 text-rose-300":"glass-card text-studio-muted"}`}><ShieldBan className="w-3 h-3"/>{blocked?"Unblock locally":"Block on this PC"}</button></div>
            </div>;
          })}
          <p className="text-[10px] text-studio-subtle">החסימה נשמרת מקומית במחשב זה בלבד; היא אינה מבטלת הרשאות Tailscale או הרשאות במחשבים אחרים.</p>
        </section>
        <ScreenShareStage
          stream={activeScreenStream}
          peerLabel={peerDisplayName || t("teammateLabel")}
          isLocalPreview={isLocalScreenPreview}
          onClose={onStopScreenShare}
        />

        <div className="flex-1 overflow-y-auto p-6 pb-24 space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h1 className="text-[18px] font-semibold text-studio-text">{t("commsTitle")}</h1>
              <p className="text-[13px] text-studio-muted mt-0.5">{t("commsSubtitle")}</p>
            </div>

            {voiceActive ? (
              <div className="flex items-center gap-2 px-3 py-1.5 rounded-xl bg-studio-emerald/10 border border-studio-emerald/35">
                <span className="w-2 h-2 rounded-full bg-studio-emerald" />
                <span className="text-[12px] font-semibold text-studio-emerald">
                  {t("activeCallFloatingTitle")}
                </span>
                <span className="font-mono text-[12px] text-studio-emerald tabular-nums ltr-isolate">
                  {formatCallTime(callStartedAt, now)}
                </span>
              </div>
            ) : (
              <button
                type="button"
                disabled={!tailscaleConnected}
                onClick={onStartVoice}
                title={!tailscaleConnected ? t("tailscaleRequiredCallDesc") : undefined}
                className="h-10 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[13px] font-semibold flex items-center gap-2 transition-colors disabled:opacity-40 disabled:cursor-not-allowed"
              >
                <Phone className="w-4 h-4" />
                <span>{t("startVoiceCall")}</span>
              </button>
            )}
          </div>

          {/* Mandatory Tailscale Prerequisite Notice */}
          {!tailscaleConnected && (
            <div className="p-4 rounded-2xl bg-studio-amber/10 border border-studio-amber/35 flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-start gap-3 min-w-0">
                <div className="w-9 h-9 rounded-xl bg-studio-amber/15 border border-studio-amber/35 text-studio-amber flex items-center justify-center shrink-0">
                  <AlertTriangle className="w-4 h-4" />
                </div>
                <div className="min-w-0">
                  <div className="text-[13.5px] font-semibold text-studio-text">
                    {t("tailscaleRequiredCallTitle")}
                  </div>
                  <p className="text-[12px] text-studio-muted mt-0.5">
                    {t("tailscaleRequiredCallDesc")}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  onClick={onRefreshPeers}
                  className="h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text flex items-center gap-1.5 transition-colors"
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                  <span>{t("refreshPeers")}</span>
                </button>
                <button
                  type="button"
                  onClick={onOpenNetworkSettings}
                  className="h-8 px-3.5 rounded-lg bg-studio-amber/20 hover:bg-studio-amber/30 border border-studio-amber/40 text-studio-amber text-[12px] font-semibold transition-colors"
                >
                  {t("openNetworkSettingsBtn")}
                </button>
              </div>
            </div>
          )}

          {/* Live Participants Stage (Shown when in a call or connected to a peer) */}
          {(voiceActive || connectedPeer) && (
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3.5">
              {/* Local Participant Card (You) */}
              <div
                className={`p-4 rounded-2xl glass-panel border transition-all flex items-center justify-between gap-4 ${
                  localSpeaking ? "border-studio-emerald/70" : "border-white/10"
                }`}
              >
                <div className="flex items-center gap-3.5 min-w-0">
                  {avatarDataUrl ? (
                    <img
                      src={avatarDataUrl}
                      alt={username}
                      className={`w-12 h-12 rounded-2xl object-cover border-2 shrink-0 transition-all ${
                        localSpeaking
                          ? "border-studio-emerald ring-2 ring-studio-emerald/35"
                          : "border-white/15"
                      }`}
                    />
                  ) : (
                    <div
                      dir="auto"
                      className={`w-12 h-12 rounded-2xl bg-studio-surface text-studio-accent font-sans text-[16px] font-bold leading-none flex items-center justify-center border-2 shrink-0 transition-all ${
                        localSpeaking
                          ? "border-studio-emerald ring-2 ring-studio-emerald/35"
                          : "border-white/15"
                      }`}
                    >
                      {username.trim().slice(0, 2).toUpperCase()}
                    </div>
                  )}

                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[14px] font-semibold text-studio-text truncate">
                        {username}
                      </span>
                      <span className="text-[11px] text-studio-subtle">({t("youLabel")})</span>
                    </div>
                    <div className="text-[11.5px] text-studio-muted mt-0.5">
                      {localSpeaking
                        ? t("speakingNow")
                        : deafened
                        ? t("deafenActive")
                        : micMuted
                        ? t("micMuted")
                        : voiceActive
                        ? t("callLiveStatus")
                        : t("readyToTalk")}
                    </div>
                  </div>
                </div>

                {/* Participant Status Icons */}
                <div className="flex items-center gap-1.5 shrink-0">
                  {isSharingScreen && (
                    <span
                      title={t("sharingScreenBadge")}
                      className="w-7 h-7 rounded-lg bg-studio-accent/15 border border-studio-accent/40 text-studio-accent flex items-center justify-center"
                    >
                      <MonitorUp className="w-3.5 h-3.5" />
                    </span>
                  )}
                  {micMuted && (
                    <span
                      title={t("micMuted")}
                      className="w-7 h-7 rounded-lg bg-studio-crimson/15 border border-studio-crimson/40 text-studio-crimson flex items-center justify-center"
                    >
                      <MicOff className="w-3.5 h-3.5" />
                    </span>
                  )}
                  {deafened && (
                    <span
                      title={t("deafenActive")}
                      className="w-7 h-7 rounded-lg bg-studio-crimson/15 border border-studio-crimson/40 text-studio-crimson flex items-center justify-center"
                    >
                      <HeadphoneOff className="w-3.5 h-3.5" />
                    </span>
                  )}
                </div>
              </div>

              {/* Remote Teammate Card */}
              {connectedPeer && (
                <div className="p-4 rounded-2xl glass-panel border border-white/10 flex items-center justify-between gap-4">
                  <div className="flex items-center gap-3.5 min-w-0">
                    <div
                      dir="auto"
                      className="w-12 h-12 rounded-2xl bg-studio-accent/15 border-2 border-studio-accent/40 text-studio-accent font-sans text-[16px] font-bold leading-none flex items-center justify-center shrink-0"
                    >
                      {peerDisplayName.trim().slice(0, 2).toUpperCase()}
                    </div>
                    <div className="min-w-0">
                      <div className="text-[14px] font-semibold text-studio-text truncate">
                        {peerDisplayName}
                      </div>
                      <div className="font-mono text-[11px] text-studio-muted mt-0.5 ltr-isolate">
                        {connectedPeer.tailscaleIp}
                      </div>
                    </div>
                  </div>
                  <span className="px-2.5 py-1 rounded-lg bg-studio-emerald/15 border border-studio-emerald/35 text-[11px] font-medium text-studio-emerald shrink-0">
                    {t("statusOnline")}
                  </span>
                </div>
              )}
            </div>
          )}

          {active && (camera.localStream || camera.remoteStream) && (
            <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
              {camera.remoteStream && <CallCameraVideo stream={camera.remoteStream} label={peerDisplayName || video.remote} />}
              {camera.localStream && <CallCameraVideo stream={camera.localStream} label={video.local} local />}
            </div>
          )}
          {camera.error && <p role="alert" className="text-[12px] text-studio-crimson">{video.failed}</p>}

          {/* Online Tailscale Peers */}
          <div className="rounded-2xl glass-panel overflow-hidden">
            <div className="px-4 py-3 border-b border-white/10 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Radio className="w-4 h-4 text-studio-accent" />
                <span className="text-[13px] font-semibold text-studio-text">
                  {t("tailscalePeers")}
                </span>
                <span className="font-mono text-[10.5px] px-1.5 py-0.5 rounded bg-studio-emerald/15 text-studio-emerald tabular-nums">
                  {peers.length}
                </span>
              </div>
              <button
                type="button"
                onClick={onRefreshPeers}
                className="h-7 px-2.5 rounded-lg glass-card hover:border-studio-accent/50 text-[11.5px] text-studio-muted hover:text-studio-text flex items-center gap-1.5"
              >
                <RefreshCw className="w-3 h-3" />
                <span>{t("refreshPeers")}</span>
              </button>
            </div>

            <div className="p-3.5 grid grid-cols-1 md:grid-cols-2 gap-3">
              {peers.length === 0 ? (
                <div className="col-span-2 py-8 text-center space-y-1">
                  <div className="text-[13.5px] font-medium text-studio-text">
                    {t("noOnlinePeersTitle")}
                  </div>
                  <div className="text-[12px] text-studio-muted">{t("noOnlinePeersDesc")}</div>
                </div>
              ) : (
                peers.map((peer) => {
                  const isConnected =
                    connectedPeer?.tailscaleIp === peer.tailscaleIp && peerStatus === "connected";
                  return (
                    <div
                      key={peer.tailscaleIp}
                      className={`p-3.5 rounded-xl border flex items-center justify-between gap-3 ${
                        isConnected
                          ? "bg-studio-emerald/10 border-studio-emerald/40"
                          : "glass-card"
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="w-2 h-2 rounded-full bg-studio-emerald shrink-0" />
                          <span className="text-[13.5px] font-semibold text-studio-text truncate ltr-isolate">
                            {peer.displayName || peer.hostName}
                          </span>
                        </div>
                        <div className="mt-1 font-mono text-[11px] text-studio-muted ltr-isolate inline-flex items-center gap-1.5">
                          <span>{peer.tailscaleIp}</span>
                          <span>·</span>
                          <span>{peer.os}</span>
                        </div>
                      </div>

                      {isConnected ? (
                        <button
                          type="button"
                          onClick={onDisconnectPeer}
                          className="h-8 px-3 rounded-lg bg-studio-crimson/15 border border-studio-crimson/40 text-studio-crimson text-[12px] font-medium flex items-center gap-1.5 shrink-0"
                        >
                          <Unplug className="w-3.5 h-3.5" />
                          <span>{t("disconnect")}</span>
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() => { if (!blockedPeers.includes(peer.id)) onConnectPeer(peer); }} disabled={blockedPeers.includes(peer.id)}
                          className="h-8 px-3.5 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] shrink-0 transition-colors"
                        >
                          {t("connect")}
                        </button>
                      )}
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </div>

        {/* Fixed Symmetrical Floating Bottom Control Bar */}
        <div className="pointer-events-none absolute inset-x-0 bottom-4 flex justify-center px-4 z-20">
          <div className="pointer-events-auto px-3 py-2 rounded-2xl bg-[#0B111A]/95 border border-white/15 shadow-2xl flex items-center gap-2">
            <button
              type="button"
              onClick={onToggleMic}
              title={micMuted ? t("unmuteMicAction") : t("muteMicAction")}
              className={`h-10 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors ${
                micMuted
                  ? "bg-studio-crimson/15 border-studio-crimson/50 text-studio-crimson"
                  : "bg-white/[0.04] hover:bg-white/[0.08] border-white/10 text-white"
              }`}
            >
              {micMuted ? <MicOff className="w-4 h-4 shrink-0" /> : <Mic className="w-4 h-4 shrink-0" />}
              <span className="hidden sm:inline">
                {micMuted ? t("unmuteMicAction") : t("muteMicAction")}
              </span>
            </button>

            <button
              type="button"
              onClick={onToggleDeafen}
              title={deafened ? t("undeafenAction") : t("deafenAction")}
              className={`h-10 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors ${
                deafened
                  ? "bg-studio-crimson/15 border-studio-crimson/50 text-studio-crimson"
                  : "bg-white/[0.04] hover:bg-white/[0.08] border-white/10 text-white"
              }`}
            >
              {deafened ? (
                <HeadphoneOff className="w-4 h-4 shrink-0" />
              ) : (
                <Headphones className="w-4 h-4 shrink-0" />
              )}
              <span className="hidden sm:inline">
                {deafened ? t("undeafenAction") : t("deafenAction")}
              </span>
            </button>

            <button
              type="button"
              disabled={!voiceActive}
              onClick={() => void handleScreenShareClick()}
              title={
                !voiceActive
                  ? t("screenShareRequiresCall")
                  : isSharingScreen
                  ? t("stopScreenShare")
                  : t("shareScreen")
              }
              className={`h-10 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors disabled:opacity-35 disabled:cursor-not-allowed ${
                isSharingScreen
                  ? "bg-studio-accent/20 border-studio-accent text-studio-accent"
                  : "bg-white/[0.04] hover:bg-white/[0.08] border-white/10 text-white"
              }`}
            >
              <MonitorUp className="w-4 h-4 shrink-0" />
              <span className="hidden sm:inline">
                {isSharingScreen ? t("stopScreenShare") : t("shareScreen")}
              </span>
            </button>

            <button
              type="button"
              disabled={!cameraAvailable || camera.starting}
              onClick={() => camera.localStream ? camera.stopCamera() : void camera.startCamera()}
              aria-label={cameraButtonLabel}
              aria-pressed={Boolean(camera.localStream)}
              title={cameraAvailable ? cameraButtonLabel : video.unavailable}
              className={`flex h-10 items-center gap-2 rounded-xl border px-3 text-[12.5px] font-medium transition-colors disabled:opacity-35 ${
                camera.localStream
                  ? "border-studio-accent bg-studio-accent/20 text-studio-accent"
                  : "border-white/10 bg-white/[0.04] text-white hover:bg-white/[0.08]"
              }`}
            >
              {camera.localStream ? <Video className="w-4 h-4 shrink-0" /> : <VideoOff className="w-4 h-4 shrink-0" />}
            </button>

            <div className="w-px h-6 bg-white/10 mx-0.5" />

            <button
              type="button"
              disabled={!voiceActive && !tailscaleConnected}
              onClick={voiceActive ? onStopVoice : onStartVoice}
              title={
                !voiceActive && !tailscaleConnected
                  ? t("tailscaleRequiredCallDesc")
                  : voiceActive
                  ? t("endVoiceCall")
                  : t("startVoiceCall")
              }
              className={`h-10 px-4 rounded-xl border text-[12.5px] font-semibold flex items-center gap-2 transition-colors disabled:opacity-40 disabled:cursor-not-allowed ${
                voiceActive
                  ? "bg-studio-crimson hover:bg-rose-600 border-studio-crimson text-white"
                  : "bg-studio-emerald/20 hover:bg-studio-emerald/30 border-studio-emerald/50 text-studio-emerald"
              }`}
            >
              {voiceActive ? (
                <PhoneOff className="w-4 h-4 shrink-0" />
              ) : (
                <Phone className="w-4 h-4 shrink-0" />
              )}
              <span>{voiceActive ? t("endVoiceCall") : t("startVoiceCall")}</span>
            </button>
          </div>
        </div>

        <ScreenPickerModal
          open={pickerOpen}
          sources={screenSources}
          loading={loadingSources}
          onSelect={(sourceId) => {
            setPickerOpen(false);
            onStartScreenShare(sourceId);
          }}
          onClose={() => setPickerOpen(false)}
        />
      </div>
    );
  }
);
