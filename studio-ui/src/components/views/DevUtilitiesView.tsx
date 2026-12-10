import { Binary, Braces, Check, Copy, KeyRound, RefreshCw } from "lucide-react";
import React, { useMemo, useState } from "react";
import { useI18n } from "../../i18n/useI18n";

type ToolTab = "json" | "secrets" | "encoding";

function generateSecureString(length: number, mode: "password" | "hex"): string {
  const bytes = new Uint8Array(length);
  window.crypto.getRandomValues(bytes);

  if (mode === "hex") {
    return Array.from(bytes)
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("")
      .slice(0, length);
  }

  const charset = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_";
  return Array.from(bytes)
    .map((b) => charset[b % charset.length])
    .join("");
}

export const DevUtilitiesView: React.FC = React.memo(() => {
  const { language, t } = useI18n();
  const [tab, setTab] = useState<ToolTab>("json");
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  // JSON Formatter state
  const [jsonInput, setJsonInput] = useState("");
  const [jsonError, setJsonError] = useState<string | null>(null);

  // Password & Key Generator state
  const [secretLength, setSecretLength] = useState(24);
  const [secretMode, setSecretMode] = useState<"password" | "hex">("password");
  const [generatedSecret, setGeneratedSecret] = useState(() => generateSecureString(24, "password"));

  // Base64 & Timestamp state
  const [b64Plain, setB64Plain] = useState("");
  const [b64Encoded, setB64Encoded] = useState("");
  const [b64Error, setB64Error] = useState<string | null>(null);
  const [unixInput, setUnixInput] = useState(() => String(Math.floor(Date.now() / 1000)));

  const copyText = async (key: string, value: string) => {
    if (!value) return;
    await navigator.clipboard.writeText(value);
    setCopiedKey(key);
    window.setTimeout(() => setCopiedKey((curr) => (curr === key ? null : curr)), 1400);
  };

  const handleFormatJson = (minify: boolean) => {
    try {
      const parsed = JSON.parse(jsonInput);
      setJsonInput(minify ? JSON.stringify(parsed) : JSON.stringify(parsed, null, 2));
      setJsonError(null);
    } catch (err) {
      setJsonError(err instanceof Error ? err.message : t("devJsonInvalid"));
    }
  };

  const handleEncodeBase64 = () => {
    try {
      const bytes = new TextEncoder().encode(b64Plain);
      let binary = "";
      bytes.forEach((b) => (binary += String.fromCharCode(b)));
      setB64Encoded(btoa(binary));
      setB64Error(null);
    } catch {
      setB64Error(t("devBase64Error"));
    }
  };

  const handleDecodeBase64 = () => {
    try {
      const binary = atob(b64Encoded.trim());
      const bytes = Uint8Array.from(binary, (c) => c.charCodeAt(0));
      setB64Plain(new TextDecoder().decode(bytes));
      setB64Error(null);
    } catch {
      setB64Error(t("devBase64Error"));
    }
  };

  const parsedDate = useMemo(() => {
    const num = Number(unixInput.trim());
    if (!Number.isFinite(num) || unixInput.trim() === "") return null;
    const ms = Math.abs(num) < 1e12 ? num * 1000 : num;
    const d = new Date(ms);
    if (Number.isNaN(d.getTime())) return null;
    return {
      local: d.toLocaleString(language === "he" ? "he-IL" : "en-US"),
      iso: d.toISOString(),
    };
  }, [language, unixInput]);

  return (
    <div className="h-full overflow-y-auto p-6 space-y-5">
      <div>
        <h1 className="text-[18px] font-semibold text-studio-text">{t("devToolsTitle")}</h1>
        <p className="text-[13px] text-studio-muted mt-0.5">{t("devToolsSubtitle")}</p>
      </div>

      {/* Tool Selector Tabs */}
      <div className="flex flex-wrap items-center gap-2">
        {(
          [
            { id: "json", label: t("devTabJson"), icon: <Braces className="w-4 h-4" /> },
            { id: "secrets", label: t("devTabSecrets"), icon: <KeyRound className="w-4 h-4" /> },
            { id: "encoding", label: t("devTabEncoding"), icon: <Binary className="w-4 h-4" /> },
          ] as const
        ).map((item) => (
          <button
            key={item.id}
            type="button"
            onClick={() => setTab(item.id)}
            className={`h-9 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors ${
              tab === item.id
                ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                : "glass-card text-studio-muted hover:text-studio-text"
            }`}
          >
            {item.icon}
            <span>{item.label}</span>
          </button>
        ))}
      </div>

      {/* Tool 1: JSON Formatter & Validator */}
      {tab === "json" && (
        <div className="p-4 rounded-2xl glass-panel space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => handleFormatJson(false)}
                className="h-8 px-3 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold"
              >
                {t("devJsonFormat")}
              </button>
              <button
                type="button"
                onClick={() => handleFormatJson(true)}
                className="h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text"
              >
                {t("devJsonMinify")}
              </button>
            </div>
            <button
              type="button"
              onClick={() => void copyText("json", jsonInput)}
              className="h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text flex items-center gap-1.5"
            >
              {copiedKey === "json" ? <Check className="w-3.5 h-3.5 text-studio-emerald" /> : <Copy className="w-3.5 h-3.5" />}
              <span>{copiedKey === "json" ? t("copiedLabel") : t("copyLabel")}</span>
            </button>
          </div>

          <textarea
            dir="ltr"
            rows={12}
            value={jsonInput}
            onChange={(e) => {
              setJsonInput(e.target.value);
              setJsonError(null);
            }}
            placeholder='{"studio": "R&A", "status": "ready"}'
            className="w-full p-3.5 rounded-xl bg-black/35 border border-white/10 font-mono text-[12px] text-slate-200 outline-none focus:border-studio-accent"
          />

          {jsonError && (
            <div className="px-3 py-2 rounded-lg bg-studio-crimson/10 border border-studio-crimson/40 text-[12px] text-studio-crimson ltr-isolate">
              {jsonError}
            </div>
          )}
        </div>
      )}

      {/* Tool 2: Secure Password & Key Generator */}
      {tab === "secrets" && (
        <div className="p-5 rounded-2xl glass-panel space-y-4 max-w-2xl">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => {
                setSecretMode("password");
                setGeneratedSecret(generateSecureString(secretLength, "password"));
              }}
              className={`h-8 px-3 rounded-lg border text-[12px] font-medium ${
                secretMode === "password"
                  ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                  : "glass-card text-studio-muted"
              }`}
            >
              {t("devSecretPassword")}
            </button>
            <button
              type="button"
              onClick={() => {
                setSecretMode("hex");
                setGeneratedSecret(generateSecureString(secretLength, "hex"));
              }}
              className={`h-8 px-3 rounded-lg border text-[12px] font-medium ${
                secretMode === "hex"
                  ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                  : "glass-card text-studio-muted"
              }`}
            >
              {t("devSecretKeyHex")}
            </button>
          </div>

          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-[12px] text-studio-muted">
              <span>{t("devSecretLength")}</span>
              <span className="font-mono text-studio-accent ltr-isolate">{secretLength}</span>
            </div>
            <input
              type="range"
              min={12}
              max={64}
              value={secretLength}
              onChange={(e) => {
                const len = Number(e.target.value);
                setSecretLength(len);
                setGeneratedSecret(generateSecureString(len, secretMode));
              }}
              className="w-full accent-sky-400"
            />
          </div>

          <div className="p-3.5 rounded-xl bg-black/35 border border-white/10 flex items-center justify-between gap-3">
            <code dir="ltr" className="font-mono text-[13px] text-white break-all flex-1">
              {generatedSecret}
            </code>
            <div className="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                onClick={() => setGeneratedSecret(generateSecureString(secretLength, secretMode))}
                className="h-8 w-8 rounded-lg glass-card hover:border-studio-accent/50 text-studio-text flex items-center justify-center"
              >
                <RefreshCw className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => void copyText("secret", generatedSecret)}
                className="h-8 px-3 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold flex items-center gap-1.5"
              >
                {copiedKey === "secret" ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                <span>{copiedKey === "secret" ? t("copiedLabel") : t("copyLabel")}</span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Tool 3: Base64 & Unix Timestamp Converter */}
      {tab === "encoding" && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <div className="p-4 rounded-2xl glass-panel space-y-3">
            <div className="text-[13.5px] font-semibold text-studio-text">{t("devBase64Title")}</div>
            <textarea
              rows={3}
              value={b64Plain}
              onChange={(e) => setB64Plain(e.target.value)}
              placeholder={t("devPlainTextPlaceholder")}
              className="w-full p-3 rounded-xl bg-black/30 border border-white/10 text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
            />
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={handleEncodeBase64}
                className="h-8 px-3 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold"
              >
                {t("devEncodeBtn")}
              </button>
              <button
                type="button"
                onClick={handleDecodeBase64}
                className="h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text"
              >
                {t("devDecodeBtn")}
              </button>
            </div>
            <textarea
              dir="ltr"
              rows={3}
              value={b64Encoded}
              onChange={(e) => setB64Encoded(e.target.value)}
              placeholder="Base64..."
              className="w-full p-3 rounded-xl bg-black/30 border border-white/10 font-mono text-[12px] text-slate-200 outline-none focus:border-studio-accent"
            />
            {b64Error && <div className="text-[12px] text-studio-crimson">{b64Error}</div>}
          </div>

          <div className="p-4 rounded-2xl glass-panel space-y-3">
            <div className="flex items-center justify-between">
              <div className="text-[13.5px] font-semibold text-studio-text">{t("devTimestampTitle")}</div>
              <button
                type="button"
                onClick={() => setUnixInput(String(Math.floor(Date.now() / 1000)))}
                className="h-7 px-2.5 rounded-lg glass-card text-[11.5px] text-studio-accent"
              >
                {t("devTimestampNow")}
              </button>
            </div>
            <input
              dir="ltr"
              type="text"
              value={unixInput}
              onChange={(e) => setUnixInput(e.target.value)}
              className="w-full h-10 px-3 rounded-xl bg-black/30 border border-white/10 font-mono text-[13px] text-white outline-none focus:border-studio-accent"
            />
            {parsedDate ? (
              <div className="space-y-2 pt-1">
                <div className="p-3 rounded-xl glass-card">
                  <div className="text-[11px] text-studio-subtle">{t("devTimestampLocal")}</div>
                  <div className="font-mono text-[12.5px] text-studio-text mt-0.5 ltr-isolate">
                    {parsedDate.local}
                  </div>
                </div>
                <div className="p-3 rounded-xl glass-card">
                  <div className="text-[11px] text-studio-subtle">ISO 8601 (UTC)</div>
                  <div className="font-mono text-[12.5px] text-studio-text mt-0.5 ltr-isolate">
                    {parsedDate.iso}
                  </div>
                </div>
              </div>
            ) : (
              <div className="text-[12px] text-studio-subtle">{t("devTimestampInvalid")}</div>
            )}
          </div>
        </div>
      )}
    </div>
  );
});
