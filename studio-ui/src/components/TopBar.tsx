import { AnimatePresence, motion } from "framer-motion";
import {
  Archive,
  FileCode2,
  Languages,
  LayoutGrid,
  Lock,
  Mic,
  Minus,
  Search,
  Settings,
  Square,
  StickyNote,
  SunMoon,
  X,
} from "lucide-react";
import React, { useEffect, useMemo, useRef, useState } from "react";
import raLogo from "../assets/ra-logo.png";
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

interface TopBarProps {
  engineOnline: boolean;
  tailscaleConnected: boolean;
  cards: BoardCard[];
  activities: FileActivityItem[];
  onNavigate: (nav: NavCategory, settingsTab?: SettingsCategory) => void;
  onCreateSnapshot: () => void;
  onToggleMic: () => void;
  onCycleTheme: () => void;
  onToggleLanguage: () => void;
  onLockStudio: () => void;
  onSearchOpened?: () => void;
}

export const TopBar: React.FC<TopBarProps> = React.memo(
  ({
    engineOnline,
    tailscaleConnected,
    cards,
    activities,
    onNavigate,
    onCreateSnapshot,
    onToggleMic,
    onCycleTheme,
    onToggleLanguage,
    onLockStudio,
    onSearchOpened,
  }) => {
    const { t } = useI18n();
    const [expanded, setExpanded] = useState(false);
    const [query, setQuery] = useState("");
    const [activeIndex, setActiveIndex] = useState(0);

    const containerRef = useRef<HTMLDivElement | null>(null);
    const inputRef = useRef<HTMLInputElement | null>(null);

    useEffect(() => {
      const onGlobalKey = (e: KeyboardEvent) => {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
          e.preventDefault();
          setExpanded(true);
          onSearchOpened?.();
          window.setTimeout(() => inputRef.current?.focus(), 40);
        }
      };
      window.addEventListener("keydown", onGlobalKey);
      return () => window.removeEventListener("keydown", onGlobalKey);
    }, []);

    useEffect(() => {
      if (!expanded) return;
      const onPointerDown = (e: MouseEvent) => {
        if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
          setExpanded(false);
          setQuery("");
        }
      };
      document.addEventListener("mousedown", onPointerDown);
      return () => document.removeEventListener("mousedown", onPointerDown);
    }, [expanded]);

    const allItems = useMemo<SearchResultItem[]>(() => {
      const items: SearchResultItem[] = [
        {
          id: "act-snapshot",
          label: t("saveSnapshot"),
          sublabel: t("navSync"),
          group: "ACTION",
          icon: <Archive className="w-3.5 h-3.5 text-studio-accent" />,
          onSelect: () => {
            onCreateSnapshot();
            onNavigate("sync");
          },
        },
        {
          id: "act-mic",
          label: `${t("trayMuteMic")} / ${t("trayUnmuteMic")}`,
          sublabel: t("navComms"),
          group: "ACTION",
          icon: <Mic className="w-3.5 h-3.5 text-studio-accent" />,
          onSelect: onToggleMic,
        },
        {
          id: "act-lang",
          label: `${t("languageLabel")} (HE / EN)`,
          sublabel: t("settingsGeneral"),
          group: "ACTION",
          icon: <Languages className="w-3.5 h-3.5 text-studio-accent" />,
          onSelect: onToggleLanguage,
        },
        {
          id: "act-theme",
          label: t("themeLabel"),
          sublabel: t("settingsGeneral"),
          group: "ACTION",
          icon: <SunMoon className="w-3.5 h-3.5 text-studio-accent" />,
          onSelect: onCycleTheme,
        },
        {
          id: "act-lock",
          label: t("signOutAndLock"),
          sublabel: t("settingsSecurity"),
          group: "ACTION",
          icon: <Lock className="w-3.5 h-3.5 text-studio-crimson" />,
          onSelect: onLockStudio,
        },
        {
          id: "set-general",
          label: t("settingsGeneral"),
          sublabel: t("settingsTitle"),
          group: "SETTINGS",
          icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />,
          onSelect: () => onNavigate("settings", "general"),
        },
        {
          id: "set-security",
          label: t("settingsSecurity"),
          sublabel: t("settingsTitle"),
          group: "SETTINGS",
          icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />,
          onSelect: () => onNavigate("settings", "security"),
        },
        {
          id: "set-network",
          label: t("settingsNetwork"),
          sublabel: t("settingsTitle"),
          group: "SETTINGS",
          icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />,
          onSelect: () => onNavigate("settings", "network"),
        },
        {
          id: "set-perf",
          label: t("settingsPerformance"),
          sublabel: t("settingsTitle"),
          group: "SETTINGS",
          icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />,
          onSelect: () => onNavigate("settings", "performance"),
        },
      ];

      for (const card of cards) {
        items.push({
          id: `card-${card.id}`,
          label: card.title,
          sublabel: `${t("navWorkspace")} · ${card.body.slice(0, 40)}`,
          group: "BOARD",
          icon:
            card.kind === "code" ? (
              <FileCode2 className="w-3.5 h-3.5 text-studio-accent" />
            ) : (
              <StickyNote className="w-3.5 h-3.5 text-studio-muted" />
            ),
          onSelect: () => onNavigate("workspace"),
        });
      }

      const seenPaths = new Set<string>();
      for (const act of activities) {
        if (seenPaths.has(act.relativePath)) continue;
        seenPaths.add(act.relativePath);
        items.push({
          id: `file-${act.id}`,
          label: act.relativePath,
          sublabel: t("navSync"),
          group: "FILE",
          icon: <LayoutGrid className="w-3.5 h-3.5 text-studio-emerald" />,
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
      if (!q) return allItems.slice(0, 7);
      return allItems
        .filter(
          (i) =>
            i.label.toLowerCase().includes(q) ||
            i.sublabel.toLowerCase().includes(q) ||
            i.group.toLowerCase().includes(q)
        )
        .slice(0, 9);
    }, [allItems, query]);

    useEffect(() => {
      setActiveIndex(0);
    }, [query]);

    const handleInputKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
      if (e.key === "Escape") {
        setExpanded(false);
        setQuery("");
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIndex((prev) => (filtered.length ? (prev + 1) % filtered.length : 0));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIndex((prev) => (filtered.length ? (prev - 1 + filtered.length) % filtered.length : 0));
      } else if (e.key === "Enter" && filtered[activeIndex]) {
        e.preventDefault();
        filtered[activeIndex].onSelect();
        setExpanded(false);
        setQuery("");
      }
    };

    return (
      <header className="drag-region h-12 shrink-0 glass-panel border-x-0 border-t-0 flex items-center justify-between px-3.5 select-none gap-3 relative z-30">
        {/* Brand */}
        <div className="flex items-center gap-2.5 shrink-0">
          <img
            src={raLogo}
            alt="R&A Studio"
            className="w-6 h-6 rounded-md border border-white/15 object-cover"
          />
          <span className="text-[13.5px] font-semibold tracking-tight text-studio-text ltr-isolate">
            {t("appName")}
          </span>
          <span className="font-mono text-[9.5px] tracking-wider uppercase px-1.5 py-0.5 rounded bg-white/[0.04] border border-white/10 text-studio-accent ltr-isolate">
            {t("version")}
          </span>
        </div>

        {/* Balanced RTL/LTR Inline Expanding Search Bar */}
        <div
          ref={containerRef}
          data-tour="topbar-search"
          className="no-drag relative flex items-center justify-center min-w-0"
        >
          <motion.div
            animate={{ width: expanded ? 420 : 276 }}
            transition={{ type: "spring", stiffness: 420, damping: 32 }}
            onClick={() => {
              if (!expanded) {
                setExpanded(true);
                onSearchOpened?.();
                window.setTimeout(() => inputRef.current?.focus(), 40);
              }
            }}
            className={`h-8 max-w-full box-border overflow-hidden rounded-lg flex items-center px-2.5 gap-2 cursor-text transition-colors ${
              expanded
                ? "bg-studio-surface/95 border border-studio-accent/60 shadow-lg"
                : "bg-white/[0.04] border border-white/10 hover:border-studio-accent/40"
            }`}
          >
            <Search className="w-3.5 h-3.5 text-studio-accent shrink-0" />
            {expanded ? (
              <>
                <input
                  ref={inputRef}
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  onKeyDown={handleInputKeyDown}
                  placeholder={t("searchPlaceholder")}
                  className="flex-1 min-w-0 bg-transparent text-[12px] text-studio-text placeholder:text-studio-subtle outline-none"
                />
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    setExpanded(false);
                    setQuery("");
                  }}
                  className="shrink-0 p-0.5 rounded hover:bg-white/10 text-studio-subtle hover:text-studio-text"
                >
                  <X className="w-3 h-3" />
                </button>
              </>
            ) : (
              <div className="flex-1 min-w-0 flex items-center justify-between gap-2 overflow-hidden text-[11.5px] text-studio-muted">
                <span className="flex-1 min-w-0 truncate text-start">
                  {t("searchPlaceholder")}
                </span>
                <kbd className="shrink-0 whitespace-nowrap font-mono text-[9.5px] leading-none px-1.5 py-1 rounded bg-black/25 border border-white/10 text-studio-subtle ltr-isolate">
                  {t("searchHint")}
                </kbd>
              </div>
            )}
          </motion.div>

          {/* Inline Live Dropdown Results */}
          <AnimatePresence>
            {expanded && (
              <motion.div
                initial={{ opacity: 0, y: 6, scale: 0.98 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: 4, scale: 0.98 }}
                transition={{ duration: 0.14 }}
                className="absolute top-10 inset-x-0 rounded-xl glass-panel border border-studio-borderStrong overflow-hidden shadow-2xl z-50"
              >
                <div className="max-h-[300px] overflow-y-auto p-1.5 space-y-0.5">
                  {filtered.length === 0 ? (
                    <div className="py-6 text-center text-[11.5px] text-studio-subtle">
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
                          setExpanded(false);
                          setQuery("");
                        }}
                        className={`w-full px-2.5 py-2 rounded-lg flex items-center justify-between gap-2 text-start transition-colors ${
                          idx === activeIndex
                            ? "bg-studio-accent/15 border border-studio-accent/40"
                            : "border border-transparent hover:bg-white/[0.04]"
                        }`}
                      >
                        <div className="flex items-center gap-2 min-w-0">
                          <span className="shrink-0">{item.icon}</span>
                          <div className="min-w-0">
                            <div className="text-[12px] font-medium text-studio-text truncate">
                              {item.label}
                            </div>
                            <div className="text-[10px] text-studio-muted truncate">
                              {item.sublabel}
                            </div>
                          </div>
                        </div>
                        <span className="font-mono text-[9px] px-1.5 py-0.5 rounded bg-white/[0.05] text-studio-subtle shrink-0 ltr-isolate">
                          {item.group}
                        </span>
                      </button>
                    ))
                  )}
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        {/* Right Status + Window Controls */}
        <div className="no-drag flex items-center gap-2 shrink-0">
          <div
            dir="ltr"
            className="hidden md:flex items-center gap-2 text-[11.5px] font-medium text-studio-text px-2.5 py-1 rounded-lg bg-white/[0.04] border border-white/10"
          >
            <span
              className={`w-2 h-2 rounded-full shrink-0 ${
                tailscaleConnected && engineOnline ? "bg-studio-emerald" : "bg-studio-crimson"
              }`}
            />
            <span>
              {tailscaleConnected ? t("statusOnline") : t("statusOffline")}
            </span>
          </div>

          <div className="w-px h-4 bg-white/10" />

          <button
            type="button"
            onClick={() => window.studioBridge?.minimizeWindow()}
            aria-label="Minimize"
            className="h-7 w-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-studio-text flex items-center justify-center transition-colors"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={() => window.studioBridge?.toggleMaximizeWindow()}
            aria-label="Maximize"
            className="h-7 w-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-studio-text flex items-center justify-center transition-colors"
          >
            <Square className="w-3 h-3" />
          </button>
          <button
            type="button"
            onClick={() => window.studioBridge?.closeWindow()}
            aria-label="Hide to Tray"
            className="h-7 w-7 rounded-md hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson flex items-center justify-center transition-colors"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </header>
    );
  }
);
