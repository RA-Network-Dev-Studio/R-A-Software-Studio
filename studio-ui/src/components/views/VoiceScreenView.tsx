import { Mic, MicOff, MonitorUp, Phone, PhoneOff, Radio, RefreshCw, Unplug } from "lucide-react";
import React from "react";
import { useI18n } from "../../i18n/useI18n";
import { PeerConnectionStatus, PeerInfo } from "../../types/studio";
import { ScreenShareStage } from "../ScreenShareStage";

interface VoiceScreenViewProps {
  peers: PeerInfo[];
  connectedPeer: PeerInfo | null;
  peerStatus: PeerConnectionStatus;
  voiceActive: boolean;
  micMuted: boolean;
  isSharingScreen: boolean;
  activeScreenStream: MediaStream | null;
  isLocalScreenPreview: boolean;
  onRefreshPeers: () => void;
  onConnectPeer: (peer: PeerInfo) => void;
  onDisconnectPeer: () => void;
  onStartVoice: () => void;
  onStopVoice: () => void;
  onToggleMic: () => void;
  onToggleScreenShare: () => void;
  onStopScreenShare: () => void;
}

export const VoiceScreenView: React.FC<VoiceScreenViewProps> = React.memo(
  ({
    peers,
    connectedPeer,
    peerStatus,
    voiceActive,
    micMuted,
    isSharingScreen,
    activeScreenStream,
    isLocalScreenPreview,
    onRefreshPeers,
    onConnectPeer,
    onDisconnectPeer,
    onStartVoice,
    onStopVoice,
    onToggleMic,
    onToggleScreenShare,
    onStopScreenShare,
  }) => {
    const { t } = useI18n();

    return (
      <div className="h-full flex flex-col overflow-hidden">
        <ScreenShareStage
          stream={activeScreenStream}
          peerLabel={connectedPeer?.displayName || connectedPeer?.hostName || "Peer"}
          isLocalPreview={isLocalScreenPreview}
          onClose={onStopScreenShare}
        />

        <div className="flex-1 overflow-y-auto p-6 space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h1 className="text-[18px] font-semibold text-studio-text">{t("commsTitle")}</h1>
              <p className="text-[13px] text-studio-muted mt-0.5">{t("commsSubtitle")}</p>
            </div>

            
          </div>

          {/* Voice & Screen Controls */}
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            <button
              type="button"
              onClick={voiceActive ? onStopVoice : onStartVoice}
              className={`h-12 px-4 rounded-xl border text-[13px] font-semibold flex items-center justify-center gap-2 transition-colors ${
                voiceActive
                  ? "bg-studio-emerald/15 border-studio-emerald/50 text-studio-emerald"
                  : "glass-card hover:border-studio-accent/50 text-studio-text"
              }`}
            >
              {voiceActive ? <PhoneOff className="w-4 h-4" /> : <Phone className="w-4 h-4" />}
              <span>{voiceActive ? t("endVoiceCall") : t("startVoiceCall")}</span>
            </button>

            <button
              type="button"
              onClick={onToggleMic}
              className={`h-12 px-4 rounded-xl border text-[13px] font-semibold flex items-center justify-center gap-2 transition-colors ${
                micMuted
                  ? "bg-studio-crimson/15 border-studio-crimson/50 text-studio-crimson"
                  : "glass-card hover:border-white/20 text-studio-text"
              }`}
            >
              {micMuted ? <MicOff className="w-4 h-4" /> : <Mic className="w-4 h-4" />}
              <span>{micMuted ? t("micMuted") : t("micLive")}</span>
            </button>

            <button
              type="button"
              onClick={onToggleScreenShare}
              className={`h-12 px-4 rounded-xl border text-[13px] font-semibold flex items-center justify-center gap-2 transition-colors ${
                isSharingScreen
                  ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                  : "glass-card hover:border-studio-accent/50 text-studio-text"
              }`}
            >
              <MonitorUp className="w-4 h-4" />
              <span>{isSharingScreen ? t("stopScreenShare") : t("shareScreen")}</span>
            </button>
          </div>

          {/* Real, Deduplicated Online Tailscale Peers */}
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
                        {/* Strict LTR isolate so IP & OS never flip in Hebrew RTL */}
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
                          onClick={() => onConnectPeer(peer)}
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
      </div>
    );
  }
);
