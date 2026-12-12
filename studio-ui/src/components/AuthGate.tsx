import { AnimatePresence, motion } from "framer-motion";
import {
  Check,
  ChevronUp,
  Eye,
  EyeOff,
  Lock,
  Minus,
  ShieldCheck,
  Square,
  Upload,
  X,
} from "lucide-react";
import React, { useEffect, useRef, useState } from "react";
import raLogo from "../assets/ra-logo.png";
import { Language } from "../i18n/translations";
import { useI18n } from "../i18n/useI18n";
import { AuthStatus } from "../types/studio";

interface AuthGateProps {
  status: AuthStatus;
  onRegister: (
    username: string,
    password: string,
    keepSignedIn: boolean
  ) => Promise<{ success: boolean; error?: string; retryAfterSec?: number }>;
  onLogin: (
    password: string,
    keepSignedIn: boolean
  ) => Promise<{ success: boolean; error?: string; retryAfterSec?: number }>;
  onImportProfile: () => Promise<{ success: boolean; canceled?: boolean; error?: string }>;
}

const FlagIL: React.FC = () => (
  <svg
    viewBox="0 0 24 16"
    className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0"
    aria-hidden="true"
  >
    <rect width="24" height="16" fill="#FFFFFF" />
    <rect y="2" width="24" height="2" fill="#0038B8" />
    <rect y="12" width="24" height="2" fill="#0038B8" />
    <polygon points="12,5.3 14.3,9.5 9.7,9.5" fill="none" stroke="#0038B8" strokeWidth="0.9" />
    <polygon points="12,10.7 14.3,6.5 9.7,6.5" fill="none" stroke="#0038B8" strokeWidth="0.9" />
  </svg>
);

const FlagUS: React.FC = () => (
  <svg
    viewBox="0 0 24 16"
    className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0"
    aria-hidden="true"
  >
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
  { value: "he", label: "עברית", flag: <FlagIL /> },
  { value: "en", label: "English", flag: <FlagUS /> },
];

export const AuthGate: React.FC<AuthGateProps> = ({
  status,
  onRegister,
  onLogin,
  onImportProfile,
}) => {
  const { language, setLanguage, t } = useI18n();
  const [username, setUsername] = useState(status.savedUsername || "");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [keepSignedIn, setKeepSignedIn] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [langMenuOpen, setLangMenuOpen] = useState(false);
  const langMenuRef = useRef<HTMLDivElement | null>(null);

  const isReturning = status.hasVault && Boolean(status.savedUsername);
  const isRtl = language === "he";
  const selectedLang = LANGUAGE_OPTIONS.find((opt) => opt.value === language) ?? LANGUAGE_OPTIONS[0];

  useEffect(() => {
    if (!langMenuOpen) return;
    const handleOutside = (e: MouseEvent) => {
      if (langMenuRef.current && !langMenuRef.current.contains(e.target as Node)) {
        setLangMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handleOutside);
    return () => document.removeEventListener("mousedown", handleOutside);
  }, [langMenuOpen]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    if (!isReturning && username.trim().length < 2) {
      setError(t("usernameTooShort"));
      return;
    }
    if (!isReturning && password.length < 12) {
      setError(t("passwordTooShort"));
      return;
    }

    setSubmitting(true);
    try {
      const res = isReturning
        ? await onLogin(password, keepSignedIn)
        : await onRegister(username.trim(), password, keepSignedIn);

      if (!res.success) {
        if (res.error === "RATE_LIMITED" && res.retryAfterSec) {
          setError(`${t("rateLimitedPrefix")} ${res.retryAfterSec} ${t("secondsSuffix")}`);
        } else {
          setError(t("invalidPassword"));
        }
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handleImport = async () => {
    setError(null);
    const res = await onImportProfile();
    if (!res.canceled && !res.success) {
      setError(t("importFailed"));
    }
  };

  return (
    <div
      dir="ltr"
      className="relative w-screen h-screen bg-[#0D0F12] text-studio-text grid grid-cols-1 md:grid-cols-2 overflow-hidden select-none"
    >
      {/* Invisible Full-Width Window Drag Bar + Frameless Window Controls */}
      <div className="drag-region absolute inset-x-0 top-0 h-11 z-30 flex items-center justify-end px-3 pointer-events-auto">
        {window.studioBridge && (
          <div className="no-drag flex items-center gap-1 rounded-lg bg-[#0D0F12]/60 backdrop-blur-md border border-white/[0.06] p-0.5">
            <button
              type="button"
              onClick={() => window.studioBridge?.minimizeWindow()}
              aria-label="Minimize"
              className="w-7 h-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-white flex items-center justify-center transition-colors"
            >
              <Minus className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={() => window.studioBridge?.toggleMaximizeWindow()}
              aria-label="Maximize"
              className="w-7 h-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-white flex items-center justify-center transition-colors"
            >
              <Square className="w-3 h-3" />
            </button>
            <button
              type="button"
              onClick={() => window.studioBridge?.quitApp()}
              aria-label="Close"
              className="w-7 h-7 rounded-md hover:bg-rose-500/20 text-studio-muted hover:text-rose-400 flex items-center justify-center transition-colors"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}
      </div>

      {/* =====================================================================
          LEFT HALF (50%): Clean Local Auth Form Panel
         ===================================================================== */}
      <section className="relative h-full bg-[#0D0F12] flex flex-col justify-between p-7 sm:p-10 border-r border-white/[0.07]">
        {/* Top Brand Header */}
        <div className="relative z-40 flex items-center gap-3 pt-1">
          <img
            src={raLogo}
            alt="R&A Software Studio"
            className="w-9 h-9 rounded-xl object-contain shrink-0"
          />
          <div className="flex items-center gap-2.5">
            <span className="text-[14px] font-semibold tracking-tight text-[#ECF0F6]">
              R&amp;A Software Studio
            </span>
            <span className="font-mono text-[9.5px] font-semibold tracking-widest uppercase px-2 py-0.5 rounded-md bg-[#5B9BD5]/12 border border-[#5B9BD5]/30 text-[#7BB3E8]">
              1.0.0-alpha.3
            </span>
          </div>
        </div>

        {/* Center Local Auth Form */}
        <div className="flex-1 flex items-center justify-center py-6">
          <motion.form
            dir={isRtl ? "rtl" : "ltr"}
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
            onSubmit={(e) => void handleSubmit(e)}
            className="w-full max-w-[380px] space-y-5"
          >
            <div className="space-y-1.5">
              <h1 className="text-[24px] font-bold text-[#ECF0F6] tracking-tight leading-tight">
                {isReturning ? t("authWelcomeBack") : t("authCreateTitle")}
              </h1>
              <p className="text-[13px] text-[#96A2B2] leading-relaxed">
                {isReturning ? t("authWelcomeSub") : t("authCreateSub")}
              </p>
            </div>

            <div className="space-y-4">
              {isReturning ? (
                <div className="p-3.5 rounded-xl bg-[#14171C] border border-white/[0.08] flex items-center gap-3">
                  <div className="w-10 h-10 rounded-xl bg-[#5B9BD5]/15 border border-[#5B9BD5]/35 text-[#7BB3E8] font-sans text-[13px] font-bold flex items-center justify-center shrink-0">
                    {(status.savedUsername || "RA").trim().slice(0, 2).toUpperCase()}
                  </div>
                  <div className="min-w-0">
                    <div className="text-[14px] font-semibold text-[#ECF0F6] truncate">
                      {status.savedUsername}
                    </div>
                    <div className="text-[11px] text-[#96A2B2] flex items-center gap-1.5 mt-0.5">
                      <ShieldCheck className="w-3.5 h-3.5 text-[#5B9BD5] shrink-0" />
                      <span className="truncate">{t("signedInAs")}</span>
                    </div>
                  </div>
                </div>
              ) : (
                <div className="space-y-1.5">
                  <label className="block text-[12px] font-medium text-[#ECF0F6]">
                    {t("usernameLabel")}
                  </label>
                  <input
                    type="text"
                    autoFocus
                    maxLength={24}
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    placeholder={t("usernamePlaceholder")}
                    className="w-full h-11 px-3.5 rounded-xl bg-[#14171C] border border-white/[0.1] text-[13.5px] text-[#ECF0F6] placeholder:text-[#667282] outline-none focus:border-[#5B9BD5] transition-colors"
                  />
                </div>
              )}

              {/* Password Field with Show/Hide Toggle */}
              <div className="space-y-1.5">
                <label htmlFor="studio-password" className="block text-[12px] font-medium text-[#ECF0F6]">
                  {t("passwordLabel")}
                </label>
                <div className="relative">
                  <input
                    type={showPassword ? "text" : "password"}
                    autoFocus={isReturning}
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    id="studio-password"
                    autoComplete={isReturning ? "current-password" : "new-password"}
                    placeholder={isReturning ? t("passwordLabel") : t("passwordTooShort")}
                    className="w-full h-11 ps-3.5 pe-11 rounded-xl bg-[#14171C] border border-white/[0.1] text-[13.5px] text-[#ECF0F6] placeholder:text-[#667282] outline-none focus:border-[#5B9BD5] transition-colors"
                  />
                  <button
                    type="button"
                    onClick={() => setShowPassword((prev) => !prev)}
                    aria-label={showPassword ? t("hidePasswordLabel") : t("showPasswordLabel")}
                    className="absolute inset-y-0 end-0 w-10 flex items-center justify-center text-[#667282] hover:text-[#ECF0F6] transition-colors"
                  >
                    {showPassword ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                  </button>
                </div>
              </div>

              {/* Keep Signed In Checkbox */}
              <button
                type="button"
                onClick={() => setKeepSignedIn((prev) => !prev)}
                className="w-full p-3 rounded-xl bg-[#14171C]/80 border border-white/[0.08] hover:border-white/[0.16] flex items-center gap-3 text-start transition-colors"
              >
                <div
                  className={`w-4 h-4 rounded border flex items-center justify-center shrink-0 transition-colors ${
                    keepSignedIn
                      ? "bg-[#5B9BD5] border-[#5B9BD5] text-[#0D0F12]"
                      : "bg-[#0D0F12] border-white/25"
                  }`}
                >
                  {keepSignedIn && <Check className="w-3 h-3 stroke-[3]" />}
                </div>
                <div className="min-w-0">
                  <div className="text-[12.5px] font-medium text-[#ECF0F6]">{t("keepSignedIn")}</div>
                  <div className="text-[11px] text-[#667282] truncate mt-0.5">
                    {t("keepSignedInHint")}
                  </div>
                </div>
              </button>

              {error && (
                <div className="p-3 rounded-xl bg-rose-500/10 border border-rose-500/35 text-[12px] text-rose-400">
                  {error}
                </div>
              )}

              <div className="space-y-2.5 pt-1">
                <button
                  type="submit"
                  disabled={submitting}
                  className="w-full h-11 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13.5px] flex items-center justify-center gap-2 transition-colors disabled:opacity-50"
                >
                  <Lock className="w-4 h-4" />
                  <span>{isReturning ? t("unlockStudio") : t("createAndEnter")}</span>
                </button>

                <button
                  type="button"
                  onClick={() => void handleImport()}
                  className="w-full h-10 rounded-xl bg-[#14171C] hover:bg-[#1A1E25] border border-white/[0.09] text-[12.5px] font-medium text-[#96A2B2] hover:text-[#ECF0F6] flex items-center justify-center gap-2 transition-colors"
                >
                  <Upload className="w-3.5 h-3.5" />
                  <span>{t("importExisting")}</span>
                </button>
              </div>
            </div>
          </motion.form>
        </div>

        {/* Bottom-Left Glass Language Select Menu (Opens Upward) */}
        <div ref={langMenuRef} className="relative w-fit z-40">
          <AnimatePresence>
            {langMenuOpen && (
              <motion.div
                initial={{ opacity: 0, y: 6, scale: 0.97 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: 6, scale: 0.97 }}
                transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }}
                className="absolute bottom-full left-0 mb-2 w-44 rounded-xl bg-[#14171C]/95 backdrop-blur-xl border border-white/[0.12] p-1.5 shadow-2xl space-y-1"
              >
                {LANGUAGE_OPTIONS.map((opt) => {
                  const active = opt.value === language;
                  return (
                    <button
                      key={opt.value}
                      type="button"
                      onClick={() => {
                        setLanguage(opt.value);
                        setLangMenuOpen(false);
                      }}
                      className={`w-full px-3 py-2 rounded-lg flex items-center justify-between text-[12.5px] transition-colors ${
                        active
                          ? "bg-[#5B9BD5]/15 text-[#7BB3E8] font-semibold"
                          : "text-[#ECF0F6] hover:bg-white/[0.06]"
                      }`}
                    >
                      <span className="flex items-center gap-2.5">
                        {opt.flag}
                        <span>{opt.label}</span>
                      </span>
                      {active && <Check className="w-3.5 h-3.5 text-[#7BB3E8]" />}
                    </button>
                  );
                })}
              </motion.div>
            )}
          </AnimatePresence>

          <button
            type="button"
            onClick={() => setLangMenuOpen((prev) => !prev)}
            className="h-9 px-3.5 rounded-xl bg-[#14171C]/90 hover:bg-[#1A1E25] border border-white/[0.1] hover:border-[#5B9BD5]/45 flex items-center gap-2.5 text-[12.5px] font-medium text-[#ECF0F6] transition-colors shadow-lg"
          >
            {selectedLang.flag}
            <span>{selectedLang.label}</span>
            <ChevronUp
              className={`w-3.5 h-3.5 text-[#96A2B2] transition-transform duration-150 ${
                langMenuOpen ? "rotate-180" : ""
              }`}
            />
          </button>
        </div>
      </section>

      {/* =====================================================================
          RIGHT HALF (50%): Tactile Visual Showcase Panel (Zero CPU Overhead)
         ===================================================================== */}
      <section className="hidden md:flex relative h-full bg-[#090B0E] flex-col items-center justify-center p-12 overflow-hidden">
        {/* Precision Dot-Matrix Texture */}
        <div
          aria-hidden="true"
          className="absolute inset-0 opacity-75"
          style={{
            backgroundImage:
              "radial-gradient(rgba(123, 179, 232, 0.16) 1px, transparent 1px), radial-gradient(rgba(255, 255, 255, 0.06) 1px, transparent 1px)",
            backgroundSize: "18px 18px, 36px 36px",
            backgroundPosition: "0 0, 9px 9px",
          }}
        />

        {/* Restrained Architectural Soft-Blue Depth Wash */}
        <div
          aria-hidden="true"
          className="absolute inset-0"
          style={{
            background:
              "radial-gradient(520px circle at 50% 45%, rgba(91, 155, 213, 0.14), transparent 68%), radial-gradient(380px circle at 80% 85%, rgba(123, 179, 232, 0.08), transparent 70%)",
          }}
        />

        {/* Subtle Edge Vignette */}
        <div
          aria-hidden="true"
          className="absolute inset-0 pointer-events-none"
          style={{
            boxShadow: "inset 0 0 120px rgba(9, 11, 14, 0.92)",
          }}
        />

        {/* Center Brand Showcase Pedestal */}
        <motion.div
          dir={isRtl ? "rtl" : "ltr"}
          initial={{ opacity: 0, scale: 0.95 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={{ duration: 0.3, ease: [0.22, 1, 0.36, 1] }}
          className="relative z-10 flex flex-col items-center text-center max-w-sm space-y-6"
        >
          <div className="p-4 rounded-[28px] bg-[#14171C]/70 backdrop-blur-xl border border-white/[0.1] shadow-[0_24px_64px_-16px_rgba(0,0,0,0.85)]">
            <img
              src={raLogo}
              alt="R&A Software Studio"
              className="w-28 h-28 rounded-2xl object-contain"
            />
          </div>

          <div className="space-y-2.5">
            <h2 className="text-[22px] font-bold tracking-tight text-[#ECF0F6]">
              R&amp;A Software Studio
            </h2>
            <p className="text-[13.5px] text-[#96A2B2] leading-relaxed">
              {t("authShowcaseTagline")}
            </p>
          </div>

          <div className="px-3.5 py-1.5 rounded-full bg-[#14171C]/80 border border-white/[0.08] text-[11px] font-medium text-[#7BB3E8]">
            {t("authShowcaseFoot")}
          </div>
        </motion.div>
      </section>
    </div>
  );
};
