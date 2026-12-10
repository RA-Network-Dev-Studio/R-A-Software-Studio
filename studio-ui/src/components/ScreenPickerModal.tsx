import { AnimatePresence, motion } from "framer-motion";
import { Monitor, X } from "lucide-react";
import React from "react";
import { useI18n } from "../i18n/useI18n";

export interface ScreenSourceItem {
  id: string;
  name: string;
  thumbnailDataUrl: string;
}

interface ScreenPickerModalProps {
  open: boolean;
  sources: ScreenSourceItem[];
  loading: boolean;
  onSelect: (sourceId: string) => void;
  onClose: () => void;
}

export const ScreenPickerModal: React.FC<ScreenPickerModalProps> = ({
  open,
  sources,
  loading,
  onSelect,
  onClose,
}) => {
  const { t } = useI18n();

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.14 }}
          onClick={onClose}
          className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
        >
          <motion.div
            initial={{ opacity: 0, scale: 0.96, y: 8 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: 8 }}
            transition={{ duration: 0.16 }}
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-2xl rounded-2xl bg-[#0B111A] border border-white/15 shadow-2xl overflow-hidden flex flex-col max-h-[80vh]"
          >
            <div className="px-5 py-3.5 border-b border-white/10 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Monitor className="w-4 h-4 text-studio-accent" />
                <h3 className="text-[14.5px] font-semibold text-white">
                  {t("selectScreenTitle")}
                </h3>
              </div>
              <button
                type="button"
                onClick={onClose}
                className="p-1 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white transition-colors"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="p-4 overflow-y-auto grid grid-cols-1 sm:grid-cols-2 gap-3">
              {loading ? (
                <div className="col-span-2 py-12 text-center text-[12.5px] text-slate-400">
                  {t("loadingScreens")}
                </div>
              ) : sources.length === 0 ? (
                <div className="col-span-2 py-12 text-center text-[12.5px] text-slate-400">
                  {t("noScreensFound")}
                </div>
              ) : (
                sources.map((src) => (
                  <button
                    key={src.id}
                    type="button"
                    onClick={() => onSelect(src.id)}
                    className="group rounded-xl bg-white/[0.03] hover:bg-studio-accent/10 border border-white/10 hover:border-studio-accent/50 p-2 text-start transition-all"
                  >
                    <div className="aspect-video w-full rounded-lg overflow-hidden bg-black border border-white/10">
                      <img
                        src={src.thumbnailDataUrl}
                        alt={src.name}
                        className="w-full h-full object-cover group-hover:scale-[1.02] transition-transform"
                      />
                    </div>
                    <div className="mt-2 px-1 text-[12px] font-medium text-slate-200 truncate">
                      {src.name}
                    </div>
                  </button>
                ))
              )}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
