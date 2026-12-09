import { AnimatePresence, motion } from "framer-motion";
import {
  Archive,
  FileCode2,
  Languages,
  LayoutGrid,
  Lock,
  Mic,
  Search,
  Settings,
  StickyNote,
  SunMoon,
} from "lucide-react";
import React, { useEffect, useMemo, useState } from "react";
import { useI18n } from "../i18n/useI18n";
import { BoardCard, FileActivityItem, NavCategory, SettingsCategory } from "../types/studio";

interface SearchResultItem {
  id: string;
  label: string;
  sublabel: string;
  group: string;
  icon: React.ReactNode;
  onSelect: () => void;
}

interface CommandSearchModalProps {
  open: boolean;
  onClose: () => void;
  cards: BoardCard[];
  activities: FileActivityItem[];
  onNavigate: (nav: NavCategory, settingsTab?: SettingsCategory) => void;
  onCreateSnapshot: () => void;
  onToggleMic: () => void;
  onCycleTheme: () => void;
  onToggleLanguage: () => void;
  onLockStudio: () => void;
}

export const CommandSearchModal: React.FC<CommandSearchModalProps> = ({
  open,
  onClose,
  cards,
  activities,
  onNavigate,
  onCreateSnapshot,
  onToggleMic,
  onCycleTheme,
  onToggleLanguage,
  onLockStudio,
}) => {
  const { t } = useI18n();
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIndex(0);
    }
  }, [open]);

  const allItems = useMemo<SearchResultItem[]>(() => {
    const items: SearchResultItem[] = [
      // Quick Actions
      {
        id: "act-snapshot",
        label: t("saveSnapshot"),
        sublabel: t("navSync"),
        group: "ACTIONS",
        icon: <Archive className="w-4 h-4 text-studio-accent" />,
        onSelect: () => {
          onCreateSnapshot();
          onNavigate("sync");
        },
      },
      {
        id: "act-mic",
        label: `${t("trayMuteMic")} / ${t("trayUnmuteMic")}`,
        sublabel: t("navComms"),
        group: "ACTIONS",
        icon: <Mic className="w-4 h-4 text-studio-accent" />,
        onSelect: () => onToggleMic(),
      },
      {
        id: "act-lang",
        label: `${t("languageLabel")} (HE / EN)`,
        sublabel: t("settingsGeneral"),
        group: "ACTIONS",
        icon: <Languages className="w-4 h-4 text-studio-accent" />,
        onSelect: () => onToggleLanguage(),
      },
      {
        id: "act-theme",
        label: t("themeLabel"),
        sublabel: t("settingsGeneral"),
        group: "ACTIONS",
        icon: <SunMoon className="w-4 h-4 text-studio-accent" />,
        onSelect: () => onCycleTheme(),
      },
      {
        id: "act-lock",
        label: t("signOutAndLock"),
        sublabel: t("settingsSecurity"),
        group: "ACTIONS",
        icon: <Lock className="w-4 h-4 text-studio-crimson" />,
        onSelect: () => onLockStudio(),
      },
      // Settings Categories
      {
        id: "set-general",
        label: t("settingsGeneral"),
        sublabel: t("settingsTitle"),
        group: "SETTINGS",
        icon: <Settings className="w-4 h-4 text-studio-muted" />,
        onSelect: () => onNavigate("settings", "general"),
      },
      {
        id: "set-security",
        label: t("settingsSecurity"),
        sublabel: t("settingsTitle"),
        group: "SETTINGS",
        icon: <Settings className="w-4 h-4 text-studio-muted" />,
        onSelect: () => onNavigate("settings", "security"),
      },
      {
        id: "set-network",
        label: t("settingsNetwork"),
        sublabel: t("settingsTitle"),
        group: "SETTINGS",
        icon: <Settings className="w-4 h-4 text-studio-muted" />,
        onSelect: () => onNavigate("settings", "network"),
      },
      {
        id: "set-perf",
        label: t("settingsPerformance"),
        sublabel: t("settingsTitle"),
        group: "SETTINGS",
        icon: <Settings className="w-4 h-4 text-studio-muted" />,
        onSelect: () => onNavigate("settings", "performance"),
      },
    ];

    // Board Cards
    for (const card of cards) {
      items.push({
        id: `card-${card.id}`,
        label: card.title,
        sublabel: `${t("navWorkspace")} · ${card.body.slice(0, 48)}`,
        group: "BOARD",
        icon:
          card.kind === "code" ? (
            <FileCode2 className="w-4 h-4 text-studio-accent" />
          ) : (
            <StickyNote className="w-4 h-4 text-studio-muted" />
          ),
        onSelect: () => onNavigate("workspace"),
      });
    }

    // Synced Files (deduplicated)
    const seenPaths = new Set<string>();
    for (const act of activities) {
      if (seenPaths.has(act.relativePath)) continue;
      seenPaths.add(act.relativePath);
      items.push({
        id: `file-${act.id}`,
        label: act.relativePath,
        sublabel: `${t("navSync")} · ${act.originHost}`,
        group: "FILES",
        icon: <LayoutGrid className="w-4 h-4 text-studio-emerald" />,
        onSelect: () => onNavigate("sync"),
      });
    }

    return items;
  }, [
    activities,
    cards,
    onCreateSnapshot,
    onCycleTheme,
    onLockStudio,
    onNavigate,
    onToggleLanguage,
    onToggleMic,
    t,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return allItems.slice(0, 10);
    return allItems
      .filter(
        (item) =>
          item.label.toLowerCase().includes(q) ||
          item.sublabel.toLowerCase().includes(q) ||
          item.group.toLowerCase().includes(q)
      )
      .slice(0, 12);
  }, [allItems, query]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIndex((prev) => (filtered.length ? (prev + 1) % filtered.length : 0));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIndex((prev) => (filtered.length ? (prev - 1 + filtered.length) % filtered.length : 0));
      } else if (e.key === "Enter" && filtered[activeIndex]) {
        e.preventDefault();
        filtered[activeIndex].onSelect();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeIndex, filtered, onClose, open]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.14 }}
          onClick={onClose}
          className="fixed inset-0 z-50 bg-black/55 backdrop-blur-xs flex items-start justify-center pt-[12vh] px-4"
        >
          <motion.div
            initial={{ opacity: 0, y: -10, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -8, scale: 0.98 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-xl rounded-xl bg-studio-panel border border-studio-borderStrong shadow-2xl overflow-hidden"
          >
            <div className="h-12 px-3.5 border-b border-studio-border flex items-center gap-2.5">
              <Search className="w-4 h-4 text-studio-accent shrink-0" />
              <input
                type="text"
                autoFocus
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={t("searchPlaceholder")}
                className="flex-1 bg-transparent text-[13px] text-studio-text placeholder:text-studio-subtle outline-none"
              />
              <kbd className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-studio-surface border border-studio-border text-studio-subtle">
                ESC
              </kbd>
            </div>

            <div className="max-h-[340px] overflow-y-auto p-2 space-y-1">
              {filtered.length === 0 ? (
                <div className="py-8 text-center text-[12px] font-mono text-studio-subtle">
                  {t("searchNoResults")}
                </div>
              ) : (
                filtered.map((item, idx) => (
                  <button
                    key={item.id}
                    type="button"
                    onMouseEnter={() => setActiveIndex(idx)}
                    onClick={() => {
                      item.onSelect();
                      onClose();
                    }}
                    className={`w-full px-3 py-2.5 rounded-lg flex items-center justify-between gap-3 text-start transition-colors ${
                      idx === activeIndex
                        ? "bg-studio-surface border border-studio-accent/50"
                        : "border border-transparent hover:bg-studio-surface/60"
                    }`}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <span className="shrink-0">{item.icon}</span>
                      <div className="min-w-0">
                        <div className="text-[12.5px] font-medium text-studio-text truncate">
                          {item.label}
                        </div>
                        <div className="font-mono text-[10px] text-studio-muted truncate">
                          {item.sublabel}
                        </div>
                      </div>
                    </div>
                    <span className="font-mono text-[9.5px] px-1.5 py-0.5 rounded bg-studio-canvas border border-studio-border text-studio-subtle shrink-0">
                      {item.group}
                    </span>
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
