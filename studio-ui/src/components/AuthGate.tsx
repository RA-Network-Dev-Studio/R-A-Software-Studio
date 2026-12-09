import { motion } from "framer-motion";
import { Check, Languages, Lock, ShieldCheck, Upload } from "lucide-react";
import React, { useState } from "react";
import raLogo from "../assets/ra-logo.png";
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

export const AuthGate: React.FC<AuthGateProps> = ({
  status,
  onRegister,
  onLogin,
  onImportProfile,
}) => {
  const { language, setLanguage, t } = useI18n();
  const [username, setUsername] = useState(status.savedUsername || "");
  const [password, setPassword] = useState("");
  const [keepSignedIn, setKeepSignedIn] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const isReturning = status.hasVault && Boolean(status.savedUsername);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    if (!isReturning && username.trim().length < 2) {
      setError(t("usernameTooShort"));
      return;
    }
    if (password.length < 6) {
      setError(t("passwordTooShort"));
      return;
    }

    setSubmitting(true);
    try {
      const res = isReturning
        ? await onLogin(password, keepSignedIn)
        : await onRegister(username.trim(), password, keepSignedIn);

      if (!res.success) {
        if (res.error === "RATE_LIMITED" && res.retryAfterSec) { setError(`${t("rateLimitedPrefix")} ${res.retryAfterSec} ${t("secondsSuffix")}`); } else { setError(t("invalidPassword")); }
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
    <div className="w-screen h-screen bg-studio-canvas studio-grid-bg flex flex-col">
      {/* Minimal Drag Header */}
      <div className="drag-region h-11 px-4 flex items-center justify-between">
        <span className="font-mono text-[10px] tracking-widest uppercase text-studio-subtle">
          {t("appName")} · {t("version")}
        </span>
        <button
          type="button"
          onClick={() => setLanguage(language === "he" ? "en" : "he")}
          className="no-drag h-7 px-2.5 rounded-md bg-studio-panel border border-studio-border hover:border-studio-accent text-[11px] font-mono text-studio-muted hover:text-studio-text flex items-center gap-1.5 transition-colors"
        >
          <Languages className="w-3.5 h-3.5 text-studio-accent" />
          <span>{language === "he" ? "English" : "עברית"}</span>
        </button>
      </div>

      {/* Centered Auth Card */}
      <div className="flex-1 flex items-center justify-center p-6">
        <motion.form
          initial={{ opacity: 0, y: 12, scale: 0.98 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
          onSubmit={(e) => void handleSubmit(e)}
          className="w-full max-w-[410px] rounded-2xl bg-studio-panel border border-studio-borderStrong shadow-2xl overflow-hidden"
        >
          <div className="p-6 pb-4 flex flex-col items-center text-center border-b border-studio-border">
            <img
              src={raLogo}
              alt="R&A Studio"
              className="w-16 h-16 rounded-xl border border-studio-borderStrong object-cover mb-3 shadow-lg"
            />
            <h1 className="text-[18px] font-semibold text-studio-text tracking-tight">
              {isReturning ? t("authWelcomeBack") : t("authCreateTitle")}
            </h1>
            <p className="text-[12px] text-studio-muted mt-1 leading-relaxed">
              {isReturning ? t("authWelcomeSub") : t("authCreateSub")}
            </p>
          </div>

          <div className="p-6 space-y-4">
            {isReturning ? (
              <div className="p-3 rounded-lg bg-studio-surface border border-studio-border flex items-center justify-between">
                <div className="flex items-center gap-2.5">
                  <div className="w-8 h-8 rounded-lg bg-studio-accent/15 border border-studio-accent/40 text-studio-accent font-mono text-[12px] font-bold flex items-center justify-center">
                    {(status.savedUsername || "RA").slice(0, 2).toUpperCase()}
                  </div>
                  <div>
                    <div className="text-[13px] font-semibold text-studio-text">
                      {status.savedUsername}
                    </div>
                    <div className="font-mono text-[10px] text-studio-muted flex items-center gap-1">
                      <ShieldCheck className="w-3 h-3 text-studio-accent" />
                      <span>{t("signedInAs")}</span>
                    </div>
                  </div>
                </div>
              </div>
            ) : (
              <div className="space-y-1.5">
                <label className="font-mono text-[10.5px] uppercase tracking-wider text-studio-muted">
                  {t("usernameLabel")}
                </label>
                <input
                  type="text"
                  autoFocus
                  maxLength={24}
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder={t("usernamePlaceholder")}
                  className="w-full h-10 px-3 rounded-lg bg-studio-surface border border-studio-borderStrong text-[13px] text-studio-text placeholder:text-studio-subtle outline-none focus:border-studio-accent"
                />
              </div>
            )}

            <div className="space-y-1.5">
              <label className="font-mono text-[10.5px] uppercase tracking-wider text-studio-muted">
                {t("passwordLabel")}
              </label>
              <input
                type="password"
                autoFocus={isReturning}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder={t("passwordPlaceholder")}
                className="w-full h-10 px-3 rounded-lg bg-studio-surface border border-studio-borderStrong text-[13px] text-studio-text placeholder:text-studio-subtle outline-none focus:border-studio-accent"
              />
            </div>

            {/* Professional Keep Signed In Checkbox */}
            <button
              type="button"
              onClick={() => setKeepSignedIn((prev) => !prev)}
              className="w-full p-2.5 rounded-lg bg-studio-surface/70 border border-studio-border hover:border-studio-borderStrong flex items-center gap-3 text-start transition-colors"
            >
              <div
                className={`w-4 h-4 rounded border flex items-center justify-center shrink-0 transition-colors ${
                  keepSignedIn
                    ? "bg-studio-accent border-studio-accent text-studio-accentInk"
                    : "bg-studio-canvas border-studio-borderStrong"
                }`}
              >
                {keepSignedIn && <Check className="w-3 h-3 stroke-[3]" />}
              </div>
              <div className="min-w-0">
                <div className="text-[12px] font-medium text-studio-text">{t("keepSignedIn")}</div>
                <div className="text-[10px] font-mono text-studio-subtle truncate">
                  {t("keepSignedInHint")}
                </div>
              </div>
            </button>

            {error && (
              <div className="p-2.5 rounded-lg bg-studio-crimson/10 border border-studio-crimson/40 text-[11.5px] text-studio-crimson">
                {error}
              </div>
            )}

            <button
              type="submit"
              disabled={submitting}
              className="w-full h-10 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[13px] flex items-center justify-center gap-2 transition-colors disabled:opacity-50"
            >
              <Lock className="w-4 h-4" />
              <span>{isReturning ? t("unlockStudio") : t("createAndEnter")}</span>
            </button>

            <button
              type="button"
              onClick={() => void handleImport()}
              className="w-full h-9 rounded-lg bg-studio-surface border border-studio-border hover:border-studio-borderStrong text-[11.5px] text-studio-muted hover:text-studio-text flex items-center justify-center gap-1.5 transition-colors"
            >
              <Upload className="w-3.5 h-3.5" />
              <span>{t("importExisting")}</span>
            </button>
          </div>
        </motion.form>
      </div>
    </div>
  );
};
