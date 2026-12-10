import { AnimatePresence, motion } from "framer-motion";
import { X } from "lucide-react";
import React, { useCallback, useEffect, useState } from "react";
import raLogo from "../assets/ra-logo.png";
import { DesktopNotificationPayload, NotificationAccent } from "../types/studio";
import { playNotificationPreset } from "../utils/sound";

const ACCENT_MAP: Record<NotificationAccent, { bar: string; badgeBg: string; badgeBorder: string }> = {
  cyan: {
    bar: "#5B9BD5",
    badgeBg: "rgba(91, 155, 213, 0.14)",
    badgeBorder: "rgba(91, 155, 213, 0.35)",
  },
  electric: {
    bar: "#7BB3E8",
    badgeBg: "rgba(123, 179, 232, 0.14)",
    badgeBorder: "rgba(123, 179, 232, 0.35)",
  },
  emerald: {
    bar: "#10B981",
    badgeBg: "rgba(16, 185, 129, 0.14)",
    badgeBorder: "rgba(16, 185, 129, 0.35)",
  },
  amber: {
    bar: "#F59E0B",
    badgeBg: "rgba(245, 158, 11, 0.14)",
    badgeBorder: "rgba(245, 158, 11, 0.35)",
  },
};

export const DesktopNotificationOverlay: React.FC = () => {
  const [items, setItems] = useState<DesktopNotificationPayload[]>([]);

  const dismiss = useCallback((id: string) => {
    setItems((prev) => {
      const next = prev.filter((item) => item.id !== id);
      if (next.length === 0) {
        window.studioBridge?.notifyOverlayEmpty();
      }
      return next;
    });
  }, []);

  useEffect(() => {
    const unsub = window.studioBridge?.onDesktopNotification((payload) => {
      document.documentElement.lang = payload.language;
      document.documentElement.dir = payload.language === "he" ? "rtl" : "ltr";

      playNotificationPreset(payload.soundPreset);
      setItems((prev) => [...prev.slice(-2), payload]);

      const duration = payload.durationMs ?? 4800;
      window.setTimeout(() => {
        dismiss(payload.id);
      }, duration);
    });

    return () => unsub?.();
  }, [dismiss]);

  const latestPos = items[items.length - 1]?.position ?? "bottom-right";
  const isTop = latestPos === "top-left" || latestPos === "top-right";

  return (
    <div
      className={`w-screen h-screen bg-transparent p-2.5 flex flex-col gap-2 overflow-hidden ${
        isTop ? "justify-start" : "justify-end"
      }`}
    >
      <AnimatePresence mode="popLayout" initial={false}>
        {items.map((item) => {
          const palette = ACCENT_MAP[item.accentColor] ?? ACCENT_MAP.cyan;
          const durationSec = (item.durationMs ?? 4800) / 1000;
          const isLeft = item.position === "bottom-left" || item.position === "top-left";
          const isRtl = item.language === "he";

          return (
            <motion.div
              key={item.id}
              layout
              dir={isRtl ? "rtl" : "ltr"}
              initial={{ opacity: 0, x: isLeft ? -42 : 42, scale: 0.94 }}
              animate={{ opacity: 1, x: 0, scale: 1 }}
              exit={{ opacity: 0, x: isLeft ? -36 : 36, scale: 0.94 }}
              transition={{ duration: 0.26, ease: [0.22, 1, 0.36, 1] }}
              style={{
                backgroundColor: "#0D0F12",
                border: "1px solid rgba(255, 255, 255, 0.11)",
                willChange: "transform, opacity",
              }}
              className="relative w-full rounded-xl overflow-hidden text-white"
            >
              {/* Solid Accent Edge */}
              <div
                style={{ backgroundColor: palette.bar }}
                className="absolute inset-y-0 start-0 w-1"
              />

              <div className="p-3.5 ps-4 flex items-start gap-3">
                {/* Official R&A Software Studio Logo */}
                <motion.div
                  initial={{ scale: 0.86, opacity: 0 }}
                  animate={{ scale: 1, opacity: 1 }}
                  transition={{ duration: 0.22, delay: 0.05 }}
                  style={{
                    backgroundColor: palette.badgeBg,
                    border: `1px solid ${palette.badgeBorder}`,
                  }}
                  className="w-11 h-11 rounded-xl p-1 flex items-center justify-center shrink-0"
                >
                  <img
                    src={raLogo}
                    alt="R&A Studio"
                    className="w-full h-full rounded-lg object-cover"
                  />
                </motion.div>

                <div className="min-w-0 flex-1 pt-0.5">
                  <div className="flex items-center justify-between gap-2">
                    <span
                      style={{ color: palette.bar }}
                      className="font-mono text-[10px] font-semibold tracking-wider uppercase ltr-isolate"
                    >
                      R&amp;A SOFTWARE STUDIO
                    </span>
                    <button
                      type="button"
                      onClick={() => dismiss(item.id)}
                      className="p-1 -m-1 rounded-md hover:bg-white/10 text-slate-400 hover:text-white transition-colors"
                      aria-label="Dismiss"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  </div>

                  <p
                    dir={isRtl ? "rtl" : "ltr"}
                    className="text-[13.5px] font-semibold text-white leading-snug mt-1 text-start"
                  >
                    {item.title}
                  </p>
                  {item.detail && (
                    <p
                      dir={isRtl ? "rtl" : "ltr"}
                      className="text-[12px] text-slate-300 mt-0.5 leading-relaxed text-start"
                    >
                      {isRtl ? `${item.detail}‏` : item.detail}
                    </p>
                  )}
                </div>
              </div>

              {/* Smooth GPU Linear Countdown Bar */}
              <motion.div
                initial={{ scaleX: 1 }}
                animate={{ scaleX: 0 }}
                transition={{ duration: durationSec, ease: "linear" }}
                style={{ backgroundColor: palette.bar, transformOrigin: isRtl ? "right" : "left" }}
                className="h-[2px] w-full opacity-90"
              />
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
};
