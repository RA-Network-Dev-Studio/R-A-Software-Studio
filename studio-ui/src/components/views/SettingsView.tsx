import { AnimatePresence, motion } from "framer-motion";
import {
  AlertTriangle,
  Bell,
  BellRing,
  Camera,
  Check,
  ChevronDown,
  Cpu,
  Download,
  Globe,
  Image as ImageIcon,
  Info,
  KeyRound,
  LogOut,
  Play,
  Radio,
  ShieldCheck,
  Sparkles,
  Trash2,
  Upload,
  Volume2,
  VolumeX,
} from "lucide-react";
import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import raLogo from "../../assets/ra-logo.png";
import { Language } from "../../i18n/translations";
import { useI18n } from "../../i18n/useI18n";
import {
  DecryptedIdentity,
  NotificationAccent,
  NotificationPosition,
  NotificationSettings,
  SettingsCategory,
  STUDIO_NAME,
  STUDIO_VERSION,
  ThemeMode,
} from "../../types/studio";
import { NotificationSoundPreset, playNotificationPreset } from "../../utils/sound";

interface SettingsViewProps {
  activeTab: SettingsCategory;
  onSelectTab: (tab: SettingsCategory) => void;
  themeMode: ThemeMode;
  onSetThemeMode: (mode: ThemeMode) => void;
  notifSettings: NotificationSettings;
  onUpdateNotifSettings: (patch: Partial<NotificationSettings>) => void;
  onSendTestNotification: () => void;
  identity: DecryptedIdentity;
  onUpdateProfile: (updates: {
    username?: string;
    avatarDataUrl?: string | null;
    bannerDataUrl?: string | null;
  }) => Promise<{ success: boolean; error?: string }>;
  onChangePassword: (
    currentPassword: string,
    newPassword: string
  ) => Promise<{ success: boolean; error?: string }>;
  onDeleteProfile: (currentPassword: string) => Promise<{ success: boolean; error?: string }>;
  selfIp?: string;
  tailscaleConnected: boolean;
  pollIntervalMs: number;
  onChangePollInterval: (ms: number) => void;
  lowResourceMode: boolean;
  onToggleLowResource: () => void;
  onExportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  onImportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
  onLockAndSignOut: () => void;
  showFloatingCallBar: boolean;
  onToggleFloatingCallBar: () => void;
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

const ACCENT_OPTIONS: Array<{ id: NotificationAccent; hex: string; labelKey: "accentCyan" | "accentElectric" | "accentEmerald" | "accentAmber" }> = [
  { id: "cyan", hex: "#38BDF8", labelKey: "accentCyan" },
  { id: "electric", hex: "#3B82F6", labelKey: "accentElectric" },
  { id: "emerald", hex: "#10B981", labelKey: "accentEmerald" },
  { id: "amber", hex: "#F59E0B", labelKey: "accentAmber" },
];

export const SettingsView: React.FC<SettingsViewProps> = React.memo(
  ({
    activeTab,
    onSelectTab,
    themeMode,
    onSetThemeMode,
    notifSettings,
    onUpdateNotifSettings,
    onSendTestNotification,
    identity,
    onUpdateProfile,
    onChangePassword,
    onDeleteProfile,
    selfIp,
    tailscaleConnected,
    pollIntervalMs,
    onChangePollInterval,
    lowResourceMode,
    onToggleLowResource,
    onExportProfile,
    onImportProfile,
    onLockAndSignOut,
    showFloatingCallBar,
    onToggleFloatingCallBar,
    onReplayOnboarding,
  }) => {
    const { language, setLanguage, t } = useI18n();
    const [accentTheme, setAccentTheme] = useState(() => {
      try { return localStorage.getItem("ra_studio_accent_theme_v1") || "default"; } catch { return "default"; }
    });
    useEffect(() => {
      const root = document.documentElement;
      root.classList.remove("theme-cyan", "theme-violet", "theme-emerald", "theme-amber", "theme-rose");
      if (accentTheme !== "default") root.classList.add(`theme-${accentTheme}`);
      try { localStorage.setItem("ra_studio_accent_theme_v1", accentTheme); } catch { /* ignore storage failures */ }
    }, [accentTheme]);

    // Language portal state
    const [langMenuOpen, setLangMenuOpen] = useState(false);
    const [menuPos, setMenuPos] = useState({ top: 0, left: 0, width: 280 });
    const triggerRef = useRef<HTMLButtonElement | null>(null);
    const portalMenuRef = useRef<HTMLDivElement | null>(null);

    // Profile & Security form states
    const [editName, setEditName] = useState(identity.username);
    const [profileFeedback, setProfileFeedback] = useState<{ ok: boolean; text: string } | null>(null);
    const [currentPw, setCurrentPw] = useState("");
    const [newPw, setNewPw] = useState("");
    const [confirmPw, setConfirmPw] = useState("");
    const [pwFeedback, setPwFeedback] = useState<{ ok: boolean; text: string } | null>(null);
    const [deletePw, setDeletePw] = useState("");
    const [deleteError, setDeleteError] = useState<string | null>(null);

    useEffect(() => {
      setEditName(identity.username);
    }, [identity.username]);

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
      const onResize = () => setLangMenuOpen(false);
      document.addEventListener("mousedown", onDown);
      window.addEventListener("resize", onResize);
      return () => {
        document.removeEventListener("mousedown", onDown);
        window.removeEventListener("resize", onResize);
      };
    }, [langMenuOpen]);

    const tabs: Array<{ id: SettingsCategory; label: string; icon: React.ReactNode }> = [
      { id: "general", label: t("settingsGeneral"), icon: <Globe className="w-4 h-4" /> },
      { id: "notifications", label: t("settingsNotifications"), icon: <Bell className="w-4 h-4" /> },
      { id: "security", label: t("settingsSecurity"), icon: <ShieldCheck className="w-4 h-4" /> },
      { id: "network", label: t("settingsNetwork"), icon: <Radio className="w-4 h-4" /> },
      { id: "performance", label: t("settingsPerformance"), icon: <Cpu className="w-4 h-4" /> },
      { id: "about", label: t("settingsAbout"), icon: <Info className="w-4 h-4" /> },
    ];

    const selectedLang = LANGUAGE_OPTIONS.find((o) => o.value === language) ?? LANGUAGE_OPTIONS[0];

    const pickLocalImage = async (field: "avatarDataUrl" | "bannerDataUrl") => {
      setProfileFeedback(null);
      if (window.studioBridge) {
        const res = await window.studioBridge.selectImage();
        if (res.canceled) return;
        if (res.error === "IMAGE_TOO_LARGE") {
          setProfileFeedback({ ok: false, text: t("imageTooLarge") });
          return;
        }
        if (res.dataUrl) {
          const upd = await onUpdateProfile({ [field]: res.dataUrl });
          setProfileFeedback({
            ok: upd.success,
            text: upd.success ? t("profileUpdated") : upd.error || "Error",
          });
        }
        return;
      }

      // Browser file input fallback
      const input = document.createElement("input");
      input.type = "file";
      input.accept = "image/png,image/jpeg,image/webp";
      input.onchange = () => {
        const file = input.files?.[0];
        if (!file) return;
        if (file.size > 2.5 * 1024 * 1024) {
          setProfileFeedback({ ok: false, text: t("imageTooLarge") });
          return;
        }
        const reader = new FileReader();
        reader.onload = async () => {
          const upd = await onUpdateProfile({ [field]: String(reader.result) });
          setProfileFeedback({
            ok: upd.success,
            text: upd.success ? t("profileUpdated") : upd.error || "Error",
          });
        };
        reader.readAsDataURL(file);
      };
      input.click();
    };

    const handleSaveUsername = async (e: React.FormEvent) => {
      e.preventDefault();
      setProfileFeedback(null);
      if (editName.trim().length < 2) {
        setProfileFeedback({ ok: false, text: t("usernameTooShort") });
        return;
      }
      const res = await onUpdateProfile({ username: editName.trim() });
      setProfileFeedback({
        ok: res.success,
        text: res.success ? t("profileUpdated") : t("usernameTooShort"),
      });
    };

    const handleChangePassword = async (e: React.FormEvent) => {
      e.preventDefault();
      setPwFeedback(null);
      if (newPw.length < 12) {
        setPwFeedback({ ok: false, text: t("passwordTooShort") });
        return;
      }
      if (newPw !== confirmPw) {
        setPwFeedback({ ok: false, text: t("passwordMismatch") });
        return;
      }
      const res = await onChangePassword(currentPw, newPw);
      if (res.success) {
        setCurrentPw("");
        setNewPw("");
        setConfirmPw("");
        setPwFeedback({ ok: true, text: t("passwordChanged") });
      } else {
        setPwFeedback({
          ok: false,
          text: res.error === "INVALID_PASSWORD" ? t("invalidPassword") : res.error || "Error",
        });
      }
    };

    const handleDeleteProfile = async (e: React.FormEvent) => {
      e.preventDefault();
      setDeleteError(null);
      if (!deletePw) {
        setDeleteError(t("invalidPassword"));
        return;
      }
      const res = await onDeleteProfile(deletePw);
      if (!res.success) {
        setDeleteError(res.error === "INVALID_PASSWORD" ? t("invalidPassword") : res.error || "Error");
      }
    };

    const handleExport = async () => {
      const res = await onExportProfile();
      if (res.canceled) return;
      setProfileFeedback({
        ok: res.success,
        text: res.success ? t("exportSuccess") : res.error || "Error",
      });
    };

    const handleImport = async () => {
      const res = await onImportProfile();
      if (res.canceled) return;
      setProfileFeedback({
        ok: res.success,
        text: res.success ? t("importSuccess") : t("importFailed"),
      });
    };

    const soundPresets: Array<{
      id: NotificationSoundPreset;
      label: string;
      muted?: boolean;
    }> = [
      { id: "tactile-pulse", label: t("soundTactilePulse") },
      { id: "cyber-chime", label: t("soundCyberChime") },
      { id: "minimal-soft", label: t("soundMinimalSoft") },
      { id: "mute", label: t("soundMute"), muted: true },
    ];

    const positionOptions: Array<{ id: NotificationPosition; label: string; dotClass: string }> = [
      { id: "top-left", label: t("posTopLeft"), dotClass: "top-2 left-2" },
      { id: "top-right", label: t("posTopRight"), dotClass: "top-2 right-2" },
      { id: "bottom-left", label: t("posBottomLeft"), dotClass: "bottom-2 left-2" },
      { id: "bottom-right", label: t("posBottomRight"), dotClass: "bottom-2 right-2" },
    ];

    return (
      <div className="h-full flex overflow-hidden">
        {/* Floating Glass Settings Sub-Sidebar Card (fit-content height) */}
        <div className="p-5 pe-0 shrink-0 flex flex-col">
          <nav className="w-[224px] h-fit rounded-2xl glass-panel border border-white/10 p-3 space-y-1 shadow-xl">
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
        </div>

        {/* Settings Content */}
        <div className="flex-1 overflow-y-auto p-6">
          <motion.div
            key={activeTab}
            initial={{ opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
            className="max-w-2xl space-y-5"
          >
            {/* GENERAL */}
            {activeTab === "general" && (
              <div className="p-4 rounded-2xl glass-panel flex items-center justify-between gap-4">
                <div>
                  <h2 className="text-[14.5px] font-semibold text-studio-text">ניהול ותחזוקת התוכנה</h2>
                  <p className="text-[12.5px] text-studio-muted mt-0.5">פתיחת מסך האפשרויות לעדכון, תיקון או הסרת R&amp;A Studio.</p>
                </div>
                <button
                  type="button"
                  onClick={async () => {
                    const result = await window.studioBridge?.openOptions();
                    if (!result?.success) window.alert(result?.message || "לא ניתן לפתוח את מסך האפשרויות.");
                  }}
                  className="h-10 px-4 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12px] font-semibold transition-colors shrink-0"
                >
                  פתיחת מסך אופציות תוכנה
                </button>
              </div>
            )}
            {activeTab === "general" && (
              <>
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
                        className={`h-9 px-2.5 rounded-xl border text-[12.5px] font-medium transition-colors ${
                          themeMode === mode
                            ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                            : "glass-card text-studio-muted hover:text-studio-text"
                        }`}
                      >
                        {mode === "dark"
                          ? t("themeDark")
                          : mode === "system"
                          ? t("themeSystem")
                          : t("themeLight")}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="p-4 rounded-2xl glass-panel space-y-3">
                  <div><h2 className="text-[14px] font-semibold text-studio-text">Custom Themes</h2><p className="text-[12px] text-studio-muted mt-0.5">בחרו צבע הדגשה לממשק. הבחירה נשמרת במחשב זה.</p></div>
                  <div className="flex flex-wrap gap-2">
                    {(["default","cyan","violet","emerald","amber","rose"] as const).map((theme)=>(
                      <button key={theme} type="button" onClick={()=>setAccentTheme(theme)} className={`px-3 py-2 rounded-lg border text-[11px] capitalize ${accentTheme===theme?"border-studio-accent bg-studio-accent/15 text-studio-accent":"border-white/10 text-studio-muted"}`}>{theme==="default"?"R&A Blue":theme}</button>
                    ))}
                  </div>
                </div>

                {/* Floating Active Call Bar Toggle */}
                <div className="p-4 rounded-2xl glass-panel flex items-center justify-between gap-4">
                  <div>
                    <h2 className="text-[14px] font-semibold text-studio-text">
                      {t("floatingCallBarLabel")}
                    </h2>
                    <p className="text-[12px] text-studio-muted mt-0.5">
                      {t("floatingCallBarDesc")}
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={showFloatingCallBar}
                    onClick={onToggleFloatingCallBar}
                    className={`w-11 h-6 rounded-full p-0.5 transition-colors shrink-0 ${
                      showFloatingCallBar ? "bg-studio-accent" : "bg-white/15"
                    }`}
                  >
                    <span
                      className={`block w-5 h-5 rounded-full bg-white shadow-sm transition-transform duration-150 ${
                        showFloatingCallBar ? "translate-x-5 rtl:-translate-x-5" : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>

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

            {/* DEDICATED DESKTOP OVERLAY NOTIFICATIONS TAB */}
            {activeTab === "notifications" && (
              <>
                {/* Visual 4-Corner Screen Position Picker */}
                <div className="p-4 rounded-2xl glass-panel space-y-3.5">
                  <div>
                    <h2 className="text-[14.5px] font-semibold text-studio-text">
                      {t("notifPositionLabel")}
                    </h2>
                    <p className="text-[12.5px] text-studio-muted mt-0.5">{t("notifPositionDesc")}</p>
                  </div>

                  <div className="grid grid-cols-2 gap-2.5 max-w-md" dir="ltr">
                    {positionOptions.map((pos) => {
                      const active = notifSettings.position === pos.id;
                      return (
                        <button
                          key={pos.id}
                          type="button"
                          onClick={() => onUpdateNotifSettings({ position: pos.id })}
                          className={`relative h-20 rounded-xl border p-2.5 flex items-center justify-center transition-all ${
                            active
                              ? "bg-studio-accent/12 border-studio-accent text-studio-accent shadow-sm"
                              : "glass-card text-studio-muted hover:text-studio-text hover:border-white/20"
                          }`}
                        >
                          <span
                            className={`absolute w-7 h-2.5 rounded-sm ${pos.dotClass} ${
                              active ? "bg-studio-accent" : "bg-white/20"
                            }`}
                          />
                          <span className="text-[12px] font-medium">{pos.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Sound Preset Selector with Instant Preview */}
                <div className="p-4 rounded-2xl glass-panel space-y-3">
                  <div>
                    <h2 className="text-[14.5px] font-semibold text-studio-text">
                      {t("notifSoundLabel")}
                    </h2>
                    <p className="text-[12.5px] text-studio-muted mt-0.5">{t("notifSoundDesc")}</p>
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                    {soundPresets.map((preset) => {
                      const active = notifSettings.soundPreset === preset.id;
                      return (
                        <div
                          key={preset.id}
                          onClick={() => onUpdateNotifSettings({ soundPreset: preset.id })}
                          className={`h-11 px-3 rounded-xl border flex items-center justify-between cursor-pointer transition-colors ${
                            active
                              ? "bg-studio-accent/12 border-studio-accent text-studio-accent"
                              : "glass-card text-studio-muted hover:text-studio-text"
                          }`}
                        >
                          <div className="flex items-center gap-2 text-[12.5px] font-medium">
                            {preset.muted ? (
                              <VolumeX className="w-3.5 h-3.5" />
                            ) : (
                              <Volume2 className="w-3.5 h-3.5" />
                            )}
                            <span>{preset.label}</span>
                          </div>

                          {!preset.muted && (
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                playNotificationPreset(preset.id);
                              }}
                              title="Preview"
                              className="w-7 h-7 rounded-lg bg-white/[0.06] hover:bg-studio-accent/20 text-studio-text hover:text-studio-accent flex items-center justify-center transition-colors"
                            >
                              <Play className="w-3 h-3" />
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>

                {/* Alert Accent Color + Send Test Desktop Notification */}
                <div className="p-4 rounded-2xl glass-panel space-y-4">
                  <div>
                    <h2 className="text-[14.5px] font-semibold text-studio-text">
                      {t("notifAccentLabel")}
                    </h2>
                    <p className="text-[12.5px] text-studio-muted mt-0.5">{t("notifAccentDesc")}</p>
                  </div>

                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                    {ACCENT_OPTIONS.map((opt) => {
                      const active = notifSettings.accentColor === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={() => onUpdateNotifSettings({ accentColor: opt.id })}
                          className={`h-10 px-3 rounded-xl border flex items-center gap-2 text-[12px] font-medium transition-all ${
                            active
                              ? "bg-white/[0.08] border-white/40 text-studio-text"
                              : "glass-card text-studio-muted hover:text-studio-text"
                          }`}
                        >
                          <span
                            style={{ backgroundColor: opt.hex }}
                            className="w-3 h-3 rounded-full shrink-0"
                          />
                          <span className="truncate">{t(opt.labelKey)}</span>
                        </button>
                      );
                    })}
                  </div>

                  <div className="pt-3 border-t border-white/10 flex justify-end">
                    <button
                      type="button"
                      onClick={onSendTestNotification}
                      className="h-10 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12.5px] font-semibold flex items-center gap-2 transition-colors"
                    >
                      <BellRing className="w-4 h-4" />
                      <span>{t("sendTestNotification")}</span>
                    </button>
                  </div>
                </div>
              </>
            )}

            {/* FULL PROFILE & SECURITY MANAGEMENT */}
            {activeTab === "security" && (
              <div className="space-y-5">
                {/* Visual Identity Banner + Avatar Card */}
                <div className="rounded-2xl glass-panel overflow-hidden">
                  <div className="relative h-28 bg-gradient-to-r from-[#0B1F3A] via-[#102A4C] to-[#081529]">
                    {identity.bannerDataUrl && (
                      <img
                        src={identity.bannerDataUrl}
                        alt="Profile Banner"
                        className="w-full h-full object-cover"
                      />
                    )}
                    <div className="absolute top-2.5 end-2.5 flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void pickLocalImage("bannerDataUrl")}
                        className="h-7 px-2.5 rounded-lg bg-black/55 hover:bg-black/75 border border-white/15 text-[11px] font-medium text-white flex items-center gap-1.5 backdrop-blur-md transition-colors"
                      >
                        <ImageIcon className="w-3 h-3" />
                        <span>{t("changeBanner")}</span>
                      </button>
                      {identity.bannerDataUrl && (
                        <button
                          type="button"
                          onClick={() => void onUpdateProfile({ bannerDataUrl: null })}
                          className="h-7 px-2 rounded-lg bg-black/55 hover:bg-studio-crimson/80 border border-white/15 text-[11px] text-white backdrop-blur-md transition-colors"
                        >
                          {t("removeBanner")}
                        </button>
                      )}
                    </div>
                  </div>

                  <div className="px-5 pb-5">
                    <div className="flex items-start justify-between gap-4 mb-4">
                      <div className="flex items-start gap-3.5 min-w-0">
                        <div className="relative -mt-9 shrink-0">
                          {identity.avatarDataUrl ? (
                            <img
                              src={identity.avatarDataUrl}
                              alt={identity.username}
                              className="w-[72px] h-[72px] rounded-2xl object-cover border-2 border-studio-canvas shadow-xl"
                            />
                          ) : (
                            <div
                              dir="auto"
                              className="w-[72px] h-[72px] rounded-2xl bg-studio-surface border-2 border-studio-canvas text-studio-accent font-sans text-[22px] font-bold leading-none tracking-normal flex items-center justify-center px-1 shadow-xl select-none"
                            >
                              {identity.username.trim().slice(0, 2).toUpperCase()}
                            </div>
                          )}
                        </div>
                        <div className="pt-2.5 min-w-0">
                          <div className="text-[16px] font-bold text-studio-text leading-snug truncate">
                            {identity.username}
                          </div>
                          <div className="text-[11.5px] text-studio-muted mt-0.5">
                            {t("encryptionSpec")}
                          </div>
                        </div>
                      </div>

                      <div className="flex items-center gap-1.5 pt-2.5 shrink-0">
                        <button
                          type="button"
                          onClick={() => void pickLocalImage("avatarDataUrl")}
                          className="h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[11.5px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
                        >
                          <Camera className="w-3.5 h-3.5 text-studio-accent" />
                          <span>{t("changeAvatar")}</span>
                        </button>
                        {identity.avatarDataUrl && (
                          <button
                            type="button"
                            onClick={() => void onUpdateProfile({ avatarDataUrl: null })}
                            className="h-8 px-2.5 rounded-lg glass-card hover:border-studio-crimson/50 text-[11.5px] text-studio-muted hover:text-studio-crimson transition-colors"
                          >
                            {t("removeAvatar")}
                          </button>
                        )}
                      </div>
                    </div>

                    {/* Change Username Form */}
                    <form onSubmit={handleSaveUsername} className="flex items-center gap-2.5">
                      <input
                        type="text"
                        value={editName}
                        onChange={(e) => setEditName(e.target.value)}
                        placeholder={t("usernamePlaceholder")}
                        className="flex-1 h-9 px-3 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
                      />
                      <button
                        type="submit"
                        className="h-9 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold transition-colors"
                      >
                        {t("saveUsername")}
                      </button>
                    </form>

                    {profileFeedback && (
                      <div
                        className={`mt-3 px-3 py-2 rounded-lg text-[12px] border ${
                          profileFeedback.ok
                            ? "bg-studio-emerald/10 border-studio-emerald/40 text-studio-emerald"
                            : "bg-studio-crimson/10 border-studio-crimson/40 text-studio-crimson"
                        }`}
                      >
                        {profileFeedback.text}
                      </div>
                    )}
                  </div>
                </div>

                {/* Secure Password Change */}
                <form onSubmit={handleChangePassword} className="p-4 rounded-2xl glass-panel space-y-3">
                  <div className="flex items-center gap-2">
                    <KeyRound className="w-4 h-4 text-studio-accent" />
                    <div>
                      <h3 className="text-[14px] font-semibold text-studio-text">
                        {t("changePasswordTitle")}
                      </h3>
                      <p className="text-[12px] text-studio-muted">{t("changePasswordDesc")}</p>
                    </div>
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                    <input
                      type="password"
                      value={currentPw}
                      onChange={(e) => setCurrentPw(e.target.value)}
                      placeholder={t("currentPasswordLabel")}
                      className="h-9 px-3 rounded-xl glass-card text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
                    />
                    <input
                      type="password"
                      value={newPw}
                      onChange={(e) => setNewPw(e.target.value)}
                      placeholder={t("newPasswordLabel")}
                      className="h-9 px-3 rounded-xl glass-card text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
                    />
                    <input
                      type="password"
                      value={confirmPw}
                      onChange={(e) => setConfirmPw(e.target.value)}
                      placeholder={t("confirmPasswordLabel")}
                      className="h-9 px-3 rounded-xl glass-card text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
                    />
                  </div>

                  {pwFeedback && (
                    <div
                      className={`px-3 py-2 rounded-lg text-[12px] border ${
                        pwFeedback.ok
                          ? "bg-studio-emerald/10 border-studio-emerald/40 text-studio-emerald"
                          : "bg-studio-crimson/10 border-studio-crimson/40 text-studio-crimson"
                      }`}
                    >
                      {pwFeedback.text}
                    </div>
                  )}

                  <div className="flex justify-end">
                    <button
                      type="submit"
                      className="h-9 px-4 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12px] font-semibold transition-colors"
                    >
                      {t("updatePasswordBtn")}
                    </button>
                  </div>
                </form>

                {/* Backup Export / Import & Lock */}
                <div className="p-4 rounded-2xl glass-panel flex flex-wrap items-center justify-between gap-2.5">
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => void handleExport()}
                      className="h-9 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 text-[12px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
                    >
                      <Download className="w-3.5 h-3.5 text-studio-accent" />
                      <span>{t("exportProfile")}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleImport()}
                      className="h-9 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 text-[12px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
                    >
                      <Upload className="w-3.5 h-3.5 text-studio-accent" />
                      <span>{t("importProfile")}</span>
                    </button>
                  </div>

                  <button
                    type="button"
                    onClick={onLockAndSignOut}
                    className="h-9 px-3.5 rounded-xl bg-white/[0.05] hover:bg-white/[0.1] border border-white/15 text-[12px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
                  >
                    <LogOut className="w-3.5 h-3.5" />
                    <span>{t("signOutAndLock")}</span>
                  </button>
                </div>

                {/* Danger Zone: Delete Profile */}
                <form
                  onSubmit={handleDeleteProfile}
                  className="p-4 rounded-2xl bg-studio-crimson/[0.06] border border-studio-crimson/35 space-y-3"
                >
                  <div className="flex items-center gap-2 text-studio-crimson">
                    <AlertTriangle className="w-4 h-4 shrink-0" />
                    <h3 className="text-[14px] font-semibold">{t("dangerZoneTitle")}</h3>
                  </div>
                  <p className="text-[12px] text-studio-muted">{t("dangerZoneDesc")}</p>

                  <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5">
                    <input
                      type="password"
                      value={deletePw}
                      onChange={(e) => setDeletePw(e.target.value)}
                      placeholder={t("deleteProfileConfirmHint")}
                      className="flex-1 h-9 px-3 rounded-xl bg-black/25 border border-studio-crimson/35 text-[12.5px] text-studio-text outline-none focus:border-studio-crimson"
                    />
                    <button
                      type="submit"
                      className="h-9 px-4 rounded-xl bg-studio-crimson/20 hover:bg-studio-crimson/30 border border-studio-crimson/50 text-studio-crimson text-[12px] font-semibold flex items-center justify-center gap-1.5 shrink-0 transition-colors"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                      <span>{t("deleteProfileBtn")}</span>
                    </button>
                  </div>

                  {deleteError && (
                    <div className="text-[12px] text-studio-crimson">{deleteError}</div>
                  )}
                </form>
              </div>
            )}

            {/* NETWORK */}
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

            {/* PERFORMANCE */}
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

            {/* ABOUT */}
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
