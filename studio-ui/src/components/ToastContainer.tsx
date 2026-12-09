import { AnimatePresence, motion } from "framer-motion";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import React from "react";
import { useI18n } from "../i18n/useI18n";

export interface StudioToast {
  id: string;
  title: string;
  detail?: string;
  variant: "info" | "success" | "error";
}

interface ToastContainerProps {
  toasts: StudioToast[];
  onDismiss: (id: string) => void;
}

export const ToastContainer: React.FC<ToastContainerProps> = React.memo(({ toasts, onDismiss }) => {
  const { dir } = useI18n();

  return (
    <div
      className={`fixed bottom-4 z-50 flex flex-col gap-2 pointer-events-none ${
        dir === "rtl" ? "left-4" : "right-4"
      }`}
    >
      <AnimatePresence>
        {toasts.map((toast) => (
          <motion.div
            key={toast.id}
            layout
            initial={{ opacity: 0, y: 14, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 8, scale: 0.96 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            className="pointer-events-auto w-[300px] rounded-xl glass-panel border border-studio-borderStrong p-3 shadow-2xl flex items-start justify-between gap-2.5"
          >
            <div className="flex items-start gap-2.5 min-w-0">
              {toast.variant === "success" ? (
                <CheckCircle2 className="w-4 h-4 text-studio-emerald shrink-0 mt-0.5" />
              ) : toast.variant === "error" ? (
                <AlertCircle className="w-4 h-4 text-studio-crimson shrink-0 mt-0.5" />
              ) : (
                <Info className="w-4 h-4 text-studio-accent shrink-0 mt-0.5" />
              )}
              <div className="min-w-0">
                <div className="text-[12.5px] font-medium text-studio-text leading-snug">
                  {toast.title}
                </div>
                {toast.detail && (
                  <div className="text-[11px] text-studio-muted truncate mt-0.5 ltr-isolate">
                    {toast.detail}
                  </div>
                )}
              </div>
            </div>
            <button
              type="button"
              onClick={() => onDismiss(toast.id)}
              className="p-0.5 rounded hover:bg-white/10 text-studio-subtle hover:text-studio-text shrink-0"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </motion.div>
        ))}
      </AnimatePresence>
    </div>
  );
});
