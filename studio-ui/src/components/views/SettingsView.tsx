import { AnimatePresence, motion } from "framer-motion";
import {
  BellRing,
  Check,
  ChevronDown,
  Cpu,
  Download,
  Globe,
  Info,
  LogOut,
  Radio,
  ShieldCheck,
  Sparkles,
  Upload,
  Volume2,
  VolumeX,
} from "lucide-react";
import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import raLogo from "../../assets/ra-logo.png";
import { Language } from "../../i18n/translations";
import { useI18n } from "../../i18n/useI18n";
import { SettingsCategory, STUDIO_NAME, STUDIO_VERSION, ThemeMode } from "../../types/studio";

interface SettingsViewProps {
  activeTab: SettingsCategory;
  onSelectTab: (tab: SettingsCategory) => void;
  themeMode: ThemeMode;
  onSetThemeMode: (mode: ThemeMode) => void;
  soundEnabled: boolean;
  onToggleSound: () => void;
  onTestNotification: () => void;
  username: string;
  selfIp?: string;
  tailscaleConnected: boolean;
  pollIntervalMs: number;
  onChangePollInterval: (ms: number) => void;
  lowResourceMode: boolean;
  onToggleLowResource: () => void;
  onExportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  onImportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  onLockAndSignOut: () => void;
  onReplayOnboarding: () => void;
}

const FlagIL: React.FC = () => (
  <svg viewBox="0 0 24 16" className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true">
    <rect width="24" height="16" fill="#FFFFFF" />
    <rect y="2" width="24" height="2" fill="#0038B8" />
    <rect y="12" width="24" height="2" fill="#0038B8" />
    <polygon points="12,5.3 14.3,9.5 9.7,9.5" fill="none" stroke="#0038B8" strokeWidth="0.9" />
    <polygon points="12,10.7 14.3,6.5 9.7,6.5" fill="none" stroke="#0038B8" strokeWidth="0.9" />
  </svg>
);

const FlagUS: React.FC = () => (
  <svg viewBox="0 0 24 16" className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true">
    <rect width="24" height="16" fill="#B22234" />
    <rect y="2" width="24" height="1.5" fill="#FFFFFF" />
    <rect y="5" width="24" height="1.5" fill="#FFFFFF" />
    <rect y="8" width="24" height="1.5" fill="#FFFFFF" />
    <rect y="11" width="24" height="1.5" fill="#FFFFFF" />
    <rect y="14" width="24" height="1.5" fill="#FFFFFF" />
    <rect width="10" height="8.5" fill="#3C3B6E" />
  </svg>
);

const LANGUAGE_OPTIONS: Array<{ value: Language; label: string; flag: React.ReactNode }> = [
  { value: "he", label: "עברית (Hebrew)", flag: <FlagIL /> },
  { value: "en", label: "English", flag: <FlagUS /> },
];

export const SettingsView: React.FC<SettingsViewProps> = React.memo(
  ({
    activeTab,
    onSelectTab,
    themeMode,
    onSetThemeMode,
    soundEnabled,
    onToggleSound,
    onTestNotification,
    username,
    selfIp,
    tailscaleConnected,
    pollIntervalMs,
    onChangePollInterval,
    lowResourceMode,
    onToggleLowResource,
    onExportProfile,
    onImportProfile,
    onLockAndSignOut,
    onReplayOnboarding,
  }) => {
    const { language, setLanguage, t } = useI18n();
    const [feedback, setFeedback] = useState<{ ok: boolean; text: string } | null>(null);
    const [langMenuOpen, setLangMenuOpen] = useState(false);
    const [menuPos, setMenuPos] = useState<{ top: number; left: number; width: number }>({
      top: 0,
      left: 0,
      width: 280,
    });

    const triggerRef = useRef<HTMLButtonElement | null>(null);
    const portalMenuRef = useRef<HTMLDivElement | null>(null);

    const openLangMenu = () => {
      if (triggerRef.current) {
        const r = triggerRef.current.getBoundingClientRect();
        setMenuPos({ top: r.bottom + 8, left: r.left, width: r.width });
      }
      setLangMenuOpen((prev) => !prev);
    };

    useEffect(() => {
      if (!langMenuOpen) return;
      const onDown = (e: MouseEvent) => {
        const target = e.target as Node;
        if (
          triggerRef.current &&
          !triggerRef.current.contains(target) &&
          portalMenuRef.current &&
          !portalMenuRef.current.contains(target)
        ) {
          setLangMenuOpen(false);
        }
      };
      const onScrollOrResize = () => setLangMenuOpen(false);
      document.addEventListener("mousedown", onDown);
      window.addEventListener("resize", onScrollOrResize);
      return () => {
        document.removeEventListener("mousedown", onDown);
        window.removeEventListener("resize", onScrollOrResize);
      };
    }, [langMenuOpen]);

    const tabs: Array<{ id: SettingsCategory; label: string; icon: React.ReactNode }> = [
      { id: "general", label: t("settingsGeneral"), icon: <Globe className="w-4 h-4" /> },
      { id: "security", label: t("settingsSecurity"), icon: <ShieldCheck className="w-4 h-4" /> },
      { id: "network", label: t("settingsNetwork"), icon: <Radio className="w-4 h-4" /> },
      { id: "performance", label: t("settingsPerformance"), icon: <Cpu className="w-4 h-4" /> },
      { id: "about", label: t("settingsAbout"), icon: <Info className="w-4 h-4" /> },
    ];

    const selectedLang = LANGUAGE_OPTIONS.find((o) => o.value === language) ?? LANGUAGE_OPTIONS[0];

    const handleExport = async () => {
      const res = await onExportProfile();
      if (res.canceled) return;
      setFeedback({ ok: res.success, text: res.success ? t("exportSuccess") : res.error || "Error" });
    };

    const handleImport = async () => {
      const res = await onImportProfile();
      if (res.canceled) return;
      setFeedback({ ok: res.success, text: res.success ? t("importSuccess") : t("importFailed") });
    };

    return (
      <div className="h-full flex overflow-hidden">
        {/* Internal Settings Sub-Sidebar */}
        <nav className="w-[216px] shrink-0 glass-panel border-y-0 border-s-0 p-3 space-y-1">
          <div className="px-3 py-2 text-[13.5px] font-semibold text-studio-text">
            {t("settingsTitle")}
          </div>
          {tabs.map((tab) => {
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => onSelectTab(tab.id)}
                className={`relative w-full h-9 px-3 rounded-lg flex items-center gap-2 text-[12.5px] font-medium transition-colors ${
                  active ? "text-studio-accent" : "text-studio-muted hover:text-studio-text"
                }`}
              >
                {active && (
                  <motion.div
                    layoutId="active-settings-pill"
                    transition={{ type: "spring", stiffness: 460, damping: 34 }}
                    className="absolute inset-0 rounded-lg bg-studio-accent/12 border border-studio-accent/40"
                  />
                )}
                <span className="relative z-10">{tab.icon}</span>
                <span className="relative z-10 truncate">{tab.label}</span>
              </button>
            );
          })}
        </nav>

        {/* Settings Content */}
        <div className="flex-1 overflow-y-auto p-6">
          <motion.div
            key={activeTab}
            initial={{ opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            className="max-w-2xl space-y-5"
          >
            {activeTab === "general" && (
              <>
                {/* Portal-Rendered Glass Select Menu with SVG Flags */}
                <div className="p-4 rounded-2xl glass-panel space-y-3">
                  <div>
                    <h2 className="text-[14.5px] font-semibold text-studio-text">{t("languageLabel")}</h2>
                    <p className="text-[12.5px] text-studio-muted mt-0.5">{t("languageDesc")}</p>
                  </div>

                  <button
                    ref={triggerRef}
                    type="button"
                    onClick={openLangMenu}
                    className="w-full max-w-xs h-10 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 flex items-center justify-between text-[13px] font-medium text-studio-text transition-colors"
                  >
                    <span className="flex items-center gap-2.5">
                      {selectedLang.flag}
                      <span>{selectedLang.label}</span>
                    </span>
                    <ChevronDown
                      className={`w-4 h-4 text-studio-muted transition-transform duration-150 ${
                        langMenuOpen ? "rotate-180" : ""
                      }`}
                    />
                  </button>

                  {typeof document !== "undefined" &&
                    createPortal(
                      <AnimatePresence>
                        {langMenuOpen && (
                          <motion.div
                            ref={portalMenuRef}
                            initial={{ opacity: 0, y: -4, scale: 0.98 }}
                            animate={{ opacity: 1, y: 0, scale: 1 }}
                            exit={{ opacity: 0, y: -4, scale: 0.98 }}
                            transition={{ duration: 0.14 }}
                            style={{
                              position: "fixed",
                              top: menuPos.top,
                              left: menuPos.left,
                              width: menuPos.width,
                            }}
                            className="z-[9999] rounded-xl glass-panel border border-studio-borderStrong p-1.5 space-y-1 shadow-2xl"
                          >
                            {LANGUAGE_OPTIONS.map((opt) => {
                              const isSelected = opt.value === language;
                              return (
                                <button
                                  key={opt.value}
                                  type="button"
                                  onClick={() => {
                                    setLanguage(opt.value);
                                    setLangMenuOpen(false);
                                  }}
                                  className={`w-full px-3 py-2.5 rounded-lg flex items-center justify-between text-[13px] transition-colors ${
                                    isSelected
                                      ? "bg-studio-accent/15 text-studio-accent font-semibold"
                                      : "text-studio-text hover:bg-white/[0.06]"
                                  }`}
                                >
                                  <span className="flex items-center gap-2.5">
                                    {opt.flag}
                                    <span>{opt.label}</span>
                                  </span>
                                  {isSelected && <Check className="w-3.5 h-3.5 text-studio-accent" />}
                                </button>
                              );
                            })}
                          </motion.div>
                        )}
                      </AnimatePresence>,
                      document.body
                    )}
                </div>

                {/* Theme Mode */}
                <div className="p-4 rounded-2xl glass-panel space-y-3">
                  <div>
                    <h2 className="text-[14.5px] font-semibold text-studio-text">{t("themeLabel")}</h2>
                    <p className="text-[12.5px] text-studio-muted mt-0.5">{t("themeDesc")}</p>
                  </div>
                  <div className="grid grid-cols-3 gap-2 max-w-sm">
                    {(["system", "dark", "light"] as ThemeMode[]).map((mode) => (
                      <button
                        key={mode}
                        type="button"
                        onClick={() => onSetThemeMode(mode)}
                        className={`h-9 rounded-xl border text-[12.5px] font-medium transition-colors ${
                          themeMode === mode
                            ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                            : "glass-card text-studio-muted hover:text-studio-text"
                        }`}
                      >
                        {mode === "system"
                          ? t("themeSystem")
                          : mode === "dark"
                          ? t("themeDark")
                          : t("themeLight")}
                      </button>
                    ))}
                  </div>
                </div>

                {/* Notification Sound Toggle & Live Toast Preview */}
                <div className="p-4 rounded-2xl glass-panel space-y-3.5">
                  <div className="flex items-center justify-between gap-4">
                    <div className="flex items-center gap-3">
                      {soundEnabled ? (
                        <Volume2 className="w-4 h-4 text-studio-accent shrink-0" />
                      ) : (
                        <VolumeX className="w-4 h-4 text-studio-subtle shrink-0" />
                      )}
                      <div>
                        <h2 className="text-[14px] font-semibold text-studio-text">{t("soundLabel")}</h2>
                        <p className="text-[12px] text-studio-muted mt-0.5">{t("soundDesc")}</p>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={onToggleSound}
                      className={`w-11 h-6 rounded-full p-0.5 transition-colors shrink-0 ${
                        soundEnabled ? "bg-studio-accent" : "bg-studio-borderStrong"
                      }`}
                    >
                      <div
                        className={`w-5 h-5 rounded-full bg-white transition-transform ${
                          soundEnabled ? "translate-x-5 rtl:-translate-x-5" : "translate-x-0"
                        }`}
                      />
                    </button>
                  </div>

                  <div className="pt-3 border-t border-white/10 flex items-center justify-between gap-3">
                    <span className="text-[12px] text-studio-muted">{t("testNotificationBtn")}</span>
                    <button
                      type="button"
                      onClick={onTestNotification}
                      className="h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] font-medium text-studio-text hover:text-studio-accent flex items-center gap-1.5 transition-colors"
                    >
                      <BellRing className="w-3.5 h-3.5 text-studio-accent" />
                      <span>{t("testNotificationBtn")}</span>
                    </button>
                  </div>
                </div>

                {/* Replay Interactive Spotlight Tour */}
                <div className="p-4 rounded-2xl glass-panel flex items-center justify-between gap-4">
                  <div>
                    <h2 className="text-[14px] font-semibold text-studio-text">{t("replayOnboarding")}</h2>
                    <p className="text-[12px] text-studio-muted mt-0.5">{t("replayOnboardingDesc")}</p>
                  </div>
                  <button
                    type="button"
                    onClick={onReplayOnboarding}
                    className="h-9 px-3.5 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12px] font-semibold flex items-center gap-1.5 shrink-0 transition-colors"
                  >
                    <Sparkles className="w-3.5 h-3.5" />
                    <span>{t("replayOnboarding")}</span>
                  </button>
                </div>
              </>
            )}

            {activeTab === "security" && (
              <div className="space-y-4">
                <div className="p-4 rounded-2xl glass-panel flex items-center justify-between">
                  <div>
                    <div className="text-[11px] font-medium text-studio-accent">{t("signedInAs")}</div>
                    <div className="text-[16px] font-semibold text-studio-text mt-0.5">{username}</div>
                    <div className="text-[12px] text-studio-muted mt-0.5">{t("encryptionSpec")}</div>
                  </div>
                  <ShieldCheck className="w-8 h-8 text-studio-accent" />
                </div>

                <div className="p-4 rounded-2xl glass-panel space-y-3">
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                    <button
                      type="button"
                      onClick={() => void handleExport()}
                      className="h-10 px-4 rounded-xl glass-card hover:border-studio-accent/50 text-[12.5px] font-medium text-studio-text flex items-center justify-center gap-2 transition-colors"
                    >
                      <Download className="w-4 h-4 text-studio-accent" />
                      <span>{t("exportProfile")}</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => void handleImport()}
                      className="h-10 px-4 rounded-xl glass-card hover:border-studio-accent/50 text-[12.5px] font-medium text-studio-text flex items-center justify-center gap-2 transition-colors"
                    >
                      <Upload className="w-4 h-4 text-studio-accent" />
                      <span>{t("importProfile")}</span>
                    </button>
                  </div>

                  {feedback && (
                    <div
                      className={`px-3 py-2 rounded-lg text-[12px] border ${
                        feedback.ok
                          ? "bg-studio-emerald/10 border-studio-emerald/40 text-studio-emerald"
                          : "bg-studio-crimson/10 border-studio-crimson/40 text-studio-crimson"
                      }`}
                    >
                      {feedback.text}
                    </div>
                  )}
                </div>

                <button
                  type="button"
                  onClick={onLockAndSignOut}
                  className="h-10 px-4 rounded-xl bg-studio-crimson/15 border border-studio-crimson/40 text-studio-crimson hover:bg-studio-crimson/25 text-[12.5px] font-medium flex items-center gap-2 transition-colors"
                >
                  <LogOut className="w-4 h-4" />
                  <span>{t("signOutAndLock")}</span>
                </button>
              </div>
            )}

            {activeTab === "network" && (
              <div className="space-y-4">
                <div className="p-4 rounded-2xl glass-panel flex items-center justify-between">
                  <div>
                    <div className="text-[14px] font-semibold text-studio-text">
                      {t("networkStatusLabel")}
                    </div>
                    <div className="font-mono text-[11.5px] text-studio-muted mt-0.5">
                      {t("localNodeIp")}: <span className="ltr-isolate">{selfIp || "—"}</span>
                    </div>
                  </div>
                  <span
                    className={`text-[11.5px] font-medium px-2.5 py-1 rounded-lg border ${
                      tailscaleConnected
                        ? "bg-studio-emerald/10 border-studio-emerald/40 text-studio-emerald"
                        : "bg-studio-crimson/10 border-studio-crimson/40 text-studio-crimson"
                    }`}
                  >
                    {tailscaleConnected ? t("tailscaleOnline") : t("tailscaleOffline")}
                  </span>
                </div>

                <div className="p-4 rounded-2xl glass-panel">
                  <div className="text-[14px] font-semibold text-studio-text">
                    {t("autoDiscoveryLabel")}
                  </div>
                  <p className="text-[12.5px] text-studio-muted mt-1 leading-relaxed">
                    {t("autoDiscoveryDesc")}
                  </p>
                </div>
              </div>
            )}

            {activeTab === "performance" && (
              <div className="space-y-4">
                <div className="p-4 rounded-2xl glass-panel space-y-3">
                  <div>
                    <h2 className="text-[14px] font-semibold text-studio-text">
                      {t("pollIntervalLabel")}
                    </h2>
                    <p className="text-[12.5px] text-studio-muted mt-0.5">{t("pollIntervalDesc")}</p>
                  </div>
                  <div className="grid grid-cols-3 gap-2 max-w-xs">
                    {[5000, 10000, 20000].map((ms) => (
                      <button
                        key={ms}
                        type="button"
                        onClick={() => onChangePollInterval(ms)}
                        className={`h-9 rounded-xl border font-mono text-[12px] transition-colors ltr-isolate ${
                          pollIntervalMs === ms
                            ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                            : "glass-card text-studio-muted"
                        }`}
                      >
                        {ms / 1000}s
                      </button>
                    ))}
                  </div>
                </div>

                <div className="p-4 rounded-2xl glass-panel flex items-center justify-between gap-4">
                  <div>
                    <div className="text-[14px] font-semibold text-studio-text">
                      {t("lowResourceLabel")}
                    </div>
                    <p className="text-[12.5px] text-studio-muted mt-0.5">{t("lowResourceDesc")}</p>
                  </div>
                  <button
                    type="button"
                    onClick={onToggleLowResource}
                    className={`w-11 h-6 rounded-full p-0.5 transition-colors shrink-0 ${
                      lowResourceMode ? "bg-studio-accent" : "bg-studio-borderStrong"
                    }`}
                  >
                    <div
                      className={`w-5 h-5 rounded-full bg-white transition-transform ${
                        lowResourceMode ? "translate-x-5 rtl:-translate-x-5" : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
              </div>
            )}

            {activeTab === "about" && (
              <div className="p-6 rounded-2xl glass-panel space-y-5">
                <div className="flex items-center gap-4">
                  <img
                    src={raLogo}
                    alt="R&A Studio"
                    className="w-16 h-16 rounded-2xl border border-white/15 object-cover shadow-lg shrink-0"
                  />
                  <div>
                    <div className="flex items-center gap-2.5">
                      <h2 className="text-[20px] font-bold text-studio-text ltr-isolate">
                        {STUDIO_NAME}
                      </h2>
                      <span className="font-mono text-[10px] uppercase tracking-wider px-2 py-0.5 rounded-md bg-studio-accent/15 border border-studio-accent/40 text-studio-accent ltr-isolate">
                        {STUDIO_VERSION}
                      </span>
                    </div>
                    <p className="text-[12px] text-studio-muted mt-0.5">{t("aboutTitle")}</p>
                  </div>
                </div>

                <p className="text-[13.5px] text-studio-text/90 leading-relaxed">
                  {t("aboutDescription")}
                </p>

                <div className="pt-4 border-t border-white/10 grid grid-cols-1 sm:grid-cols-2 gap-3">
                  <div className="p-3 rounded-xl glass-card">
                    <div className="text-[11px] text-studio-subtle">{t("aboutVersionLabel")}</div>
                    <div className="font-mono text-[13px] font-semibold text-studio-text mt-0.5 ltr-isolate">
                      {STUDIO_VERSION}
                    </div>
                  </div>
                  <div className="p-3 rounded-xl glass-card">
                    <div className="text-[11px] text-studio-subtle">{t("aboutArchitectureLabel")}</div>
                    <div className="text-[12.5px] font-medium text-studio-text mt-0.5">
                      {t("aboutArchitectureValue")}
                    </div>
                  </div>
                </div>
              </div>
            )}
          </motion.div>
        </div>
      </div>
    );
  }
);
