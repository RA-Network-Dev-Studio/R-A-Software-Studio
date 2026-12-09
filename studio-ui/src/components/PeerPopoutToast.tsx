import { AnimatePresence, motion } from "framer-motion";
import { Radio, UserCheck, X } from "lucide-react";
import React from "react";
import { useI18n } from "../i18n/useI18n";
import { PeerInfo } from "../types/studio";

interface PeerPopoutToastProps {
  peer: PeerInfo | null;
  onConnect: (peer: PeerInfo) => void;
  onDismiss: () => void;
}

export const PeerPopoutToast: React.FC<PeerPopoutToastProps> = React.memo(
  ({ peer, onConnect, onDismiss }) => {
    const { dir, t } = useI18n();

    return (
      <AnimatePresence>
        {peer && (
          <motion.div
            initial={{ opacity: 0, y: 18, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 12, scale: 0.96 }}
            transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }}
            className={`fixed bottom-4 z-40 w-[320px] rounded-xl bg-studio-panel border border-studio-accent/60 shadow-2xl p-3.5 space-y-3 ${
              dir === "rtl" ? "left-4" : "right-4"
            }`}
          >
            <div className="flex items-start justify-between gap-2">
              <div className="flex items-center gap-2.5 min-w-0">
                <div className="w-9 h-9 rounded-lg bg-studio-accent/15 border border-studio-accent/40 flex items-center justify-center shrink-0">
                  <Radio className="w-4 h-4 text-studio-accent" />
                </div>
                <div className="min-w-0">
                  <div className="font-mono text-[10px] uppercase tracking-wider text-studio-accent">
                    {t("peerOnlineTitle")}
                  </div>
                  <div className="text-[13px] font-semibold text-studio-text truncate">
                    {peer.displayName || peer.hostName}
                  </div>
                  <div className="font-mono text-[10px] text-studio-muted">
                    {peer.os} · {t("tailscaleOnline")}
                  </div>
                </div>
              </div>

              <button
                type="button"
                onClick={onDismiss}
                aria-label={t("peerOnlineDismiss")}
                className="p-1 rounded hover:bg-studio-elevated text-studio-muted hover:text-studio-text"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => onConnect(peer)}
                className="flex-1 h-8 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] flex items-center justify-center gap-1.5 transition-colors"
              >
                <UserCheck className="w-3.5 h-3.5" />
                <span>{t("peerOnlineConnect")}</span>
              </button>
              <button
                type="button"
                onClick={onDismiss}
                className="h-8 px-3 rounded-lg bg-studio-surface border border-studio-border text-[11.5px] text-studio-muted hover:text-studio-text transition-colors"
              >
                {t("peerOnlineDismiss")}
              </button>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    );
  }
);
