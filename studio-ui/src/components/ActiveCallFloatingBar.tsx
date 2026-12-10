import { AnimatePresence, motion } from "framer-motion";
import {
  GripHorizontal,
  HeadphoneOff,
  Headphones,
  Maximize2,
  Mic,
  MicOff,
  PhoneOff,
} from "lucide-react";
import React, { useEffect, useState } from "react";
import { useI18n } from "../i18n/useI18n";
import { PeerInfo } from "../types/studio";

interface ActiveCallFloatingBarProps {
  visible: boolean;
  callStartedAt: number | null;
  username: string;
  avatarDataUrl?: string | null;
  connectedPeer: PeerInfo | null;
  localSpeaking: boolean;
  micMuted: boolean;
  deafened: boolean;
  onToggleMic: () => void;
  onToggleDeafen: () => void;
  onReturnToCall: () => void;
  onHangup: () => void;
}

function formatDuration(startedAt: number | null, now: number): string {
  if (!startedAt) return "00:00";
  const totalSec = Math.max(0, Math.floor((now - startedAt) / 1000));
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export const ActiveCallFloatingBar: React.FC<ActiveCallFloatingBarProps> = React.memo(
  ({
    visible,
    callStartedAt,
    username,
    avatarDataUrl,
    connectedPeer,
    localSpeaking,
    micMuted,
    deafened,
    onToggleMic,
    onToggleDeafen,
    onReturnToCall,
    onHangup,
  }) => {
    const { t } = useI18n();
    const [now, setNow] = useState(Date.now());

    useEffect(() => {
      if (!visible || !callStartedAt) return;
      setNow(Date.now());
      const timer = window.setInterval(() => setNow(Date.now()), 1000);
      return () => window.clearInterval(timer);
    }, [callStartedAt, visible]);

    const peerName = connectedPeer?.displayName || connectedPeer?.hostName || "";

    return (
      <AnimatePresence>
        {visible && (
          <motion.div
            drag
            dragMomentum={false}
            dragElastic={0.04}
            initial={{ opacity: 0, y: 16, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 12, scale: 0.96 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            className="fixed bottom-5 end-5 z-40 w-[328px] rounded-2xl bg-[#0B111A]/95 border border-white/15 shadow-2xl overflow-hidden select-none"
          >
            {/* Draggable Header */}
            <div className="px-3.5 py-2 border-b border-white/10 bg-white/[0.03] flex items-center justify-between gap-2 cursor-grab active:cursor-grabbing">
              <div className="flex items-center gap-2 min-w-0">
                <span className="w-2 h-2 rounded-full bg-studio-emerald shrink-0" />
                <span className="text-[12px] font-semibold text-white truncate">
                  {t("activeCallFloatingTitle")}
                </span>
              </div>

              <div className="flex items-center gap-2 shrink-0">
                <span className="font-mono text-[11px] text-studio-emerald tabular-nums ltr-isolate">
                  {formatDuration(callStartedAt, now)}
                </span>
                <GripHorizontal className="w-3.5 h-3.5 text-slate-500" />
              </div>
            </div>

            {/* Participants & Quick Controls */}
            <div className="p-3 flex items-center justify-between gap-3">
              {/* Compact Participant Avatars */}
              <div className="flex items-center gap-2 min-w-0">
                <div className="relative shrink-0">
                  {avatarDataUrl ? (
                    <img
                      src={avatarDataUrl}
                      alt={username}
                      className={`w-9 h-9 rounded-xl object-cover border transition-all ${
                        localSpeaking
                          ? "border-studio-emerald ring-2 ring-studio-emerald/45"
                          : "border-white/15"
                      }`}
                    />
                  ) : (
                    <div
                      dir="auto"
                      className={`w-9 h-9 rounded-xl bg-studio-surface text-studio-accent font-sans text-[12px] font-bold leading-none flex items-center justify-center border transition-all ${
                        localSpeaking
                          ? "border-studio-emerald ring-2 ring-studio-emerald/45"
                          : "border-white/15"
                      }`}
                    >
                      {username.trim().slice(0, 2).toUpperCase()}
                    </div>
                  )}
                </div>

                {connectedPeer && (
                  <div
                    dir="auto"
                    title={peerName}
                    className="w-9 h-9 rounded-xl bg-studio-accent/15 border border-studio-accent/35 text-studio-accent font-sans text-[12px] font-bold leading-none flex items-center justify-center shrink-0"
                  >
                    {peerName.trim().slice(0, 2).toUpperCase()}
                  </div>
                )}

                <div className="min-w-0">
                  <div className="text-[12px] font-medium text-white truncate">
                    {peerName || username}
                  </div>
                  <div className="text-[10.5px] text-slate-400 truncate">
                    {deafened
                      ? t("deafenActive")
                      : micMuted
                      ? t("micMuted")
                      : t("callLiveStatus")}
                  </div>
                </div>
              </div>

              {/* Compact Action Controls */}
              <div className="flex items-center gap-1.5 shrink-0">
                <button
                  type="button"
                  onClick={onToggleMic}
                  title={micMuted ? t("unmuteMicAction") : t("muteMicAction")}
                  className={`w-8 h-8 rounded-lg border flex items-center justify-center transition-colors ${
                    micMuted
                      ? "bg-studio-crimson/20 border-studio-crimson/50 text-studio-crimson"
                      : "bg-white/[0.05] border-white/10 text-slate-200 hover:bg-white/10"
                  }`}
                >
                  {micMuted ? <MicOff className="w-3.5 h-3.5" /> : <Mic className="w-3.5 h-3.5" />}
                </button>

                <button
                  type="button"
                  onClick={onToggleDeafen}
                  title={deafened ? t("undeafenAction") : t("deafenAction")}
                  className={`w-8 h-8 rounded-lg border flex items-center justify-center transition-colors ${
                    deafened
                      ? "bg-studio-crimson/20 border-studio-crimson/50 text-studio-crimson"
                      : "bg-white/[0.05] border-white/10 text-slate-200 hover:bg-white/10"
                  }`}
                >
                  {deafened ? (
                    <HeadphoneOff className="w-3.5 h-3.5" />
                  ) : (
                    <Headphones className="w-3.5 h-3.5" />
                  )}
                </button>

                <button
                  type="button"
                  onClick={onReturnToCall}
                  title={t("returnToCall")}
                  className="w-8 h-8 rounded-lg bg-white/[0.05] border border-white/10 text-studio-accent hover:bg-studio-accent/15 flex items-center justify-center transition-colors"
                >
                  <Maximize2 className="w-3.5 h-3.5" />
                </button>

                <button
                  type="button"
                  onClick={onHangup}
                  title={t("endVoiceCall")}
                  className="w-8 h-8 rounded-lg bg-studio-crimson/20 hover:bg-studio-crimson/35 border border-studio-crimson/50 text-studio-crimson flex items-center justify-center transition-colors"
                >
                  <PhoneOff className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    );
  }
);
