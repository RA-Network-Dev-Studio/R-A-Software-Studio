import { useCallback, useEffect, useState } from "react";
import { AuthStatus, DecryptedIdentity } from "../types/studio";

const BROWSER_VAULT_KEY = "ra_studio_browser_vault_v1";
const BROWSER_KEEP_KEY = "ra_studio_browser_session_v1";

export function useAuthVault() {
  const [loading, setLoading] = useState(true);
  const [status, setStatus] = useState<AuthStatus>({
    hasVault: false,
    savedUsername: null,
    keepSignedInAvailable: true,
    autoUnlocked: false,
    identity: null,
  });

  const refreshStatus = useCallback(async () => {
    setLoading(true);
    try {
      if (window.studioBridge) {
        const res = await window.studioBridge.authGetStatus();
        setStatus(res);
      } else {
        // Standalone Vite browser preview fallback
        const raw = localStorage.getItem(BROWSER_VAULT_KEY);
        const keep = localStorage.getItem(BROWSER_KEEP_KEY);
        if (!raw) {
          setStatus({
            hasVault: false,
            savedUsername: null,
            keepSignedInAvailable: true,
            autoUnlocked: false,
            identity: null,
          });
        } else {
          const parsed = JSON.parse(raw) as { username: string; createdAt: number };
          const unlocked: DecryptedIdentity | null = keep
            ? { username: parsed.username, identityKeyHex: "browser-dev-key", createdAt: parsed.createdAt }
            : null;
          setStatus({
            hasVault: true,
            savedUsername: parsed.username,
            keepSignedInAvailable: true,
            autoUnlocked: Boolean(unlocked),
            identity: unlocked,
          });
        }
      }
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  const register = useCallback(
    async (username: string, password: string, keepSignedIn: boolean) => {
      if (window.studioBridge) {
        const res = await window.studioBridge.authRegister(username, password, keepSignedIn);
        if (res.success && res.identity) {
          setStatus({
            hasVault: true,
            savedUsername: res.identity.username,
            keepSignedInAvailable: true,
            autoUnlocked: true,
            identity: res.identity,
          });
        }
        return res;
      }

      // Browser fallback
      const identity: DecryptedIdentity = {
        username: username.trim(),
        identityKeyHex: "browser-dev-key",
        createdAt: Date.now(),
      };
      localStorage.setItem(BROWSER_VAULT_KEY, JSON.stringify({ username: identity.username, password, createdAt: identity.createdAt }));
      if (keepSignedIn) localStorage.setItem(BROWSER_KEEP_KEY, "1");
      setStatus({
        hasVault: true,
        savedUsername: identity.username,
        keepSignedInAvailable: true,
        autoUnlocked: true,
        identity,
      });
      return { success: true, identity };
    },
    []
  );

  const login = useCallback(async (password: string, keepSignedIn: boolean) => {
    if (window.studioBridge) {
      const res = await window.studioBridge.authLogin(password, keepSignedIn);
      if (res.success && res.identity) {
        setStatus((prev) => ({
          ...prev,
          autoUnlocked: true,
          identity: res.identity ?? null,
        }));
      }
      return res;
    }

    const raw = localStorage.getItem(BROWSER_VAULT_KEY);
    if (!raw) return { success: false, error: "No vault found" };
    const parsed = JSON.parse(raw) as { username: string; password: string; createdAt: number };
    if (parsed.password !== password) {
      return { success: false, error: "INVALID_PASSWORD" };
    }
    if (keepSignedIn) localStorage.setItem(BROWSER_KEEP_KEY, "1");
    else localStorage.removeItem(BROWSER_KEEP_KEY);

    const identity: DecryptedIdentity = {
      username: parsed.username,
      identityKeyHex: "browser-dev-key",
      createdAt: parsed.createdAt,
    };
    setStatus((prev) => ({ ...prev, autoUnlocked: true, identity }));
    return { success: true, identity };
  }, []);

  const lock = useCallback(async () => {
    if (window.studioBridge) {
      await window.studioBridge.authLock();
    } else {
      localStorage.removeItem(BROWSER_KEEP_KEY);
    }
    setStatus((prev) => ({ ...prev, autoUnlocked: false, identity: null }));
  }, []);

  const exportProfile = useCallback(async () => {
    if (window.studioBridge) {
      return window.studioBridge.authExportProfile();
    }
    return { success: false, error: "Desktop app required for native file export." };
  }, []);

  const importProfile = useCallback(async () => {
    if (window.studioBridge) {
      const res = await window.studioBridge.authImportProfile();
      if (res.success) {
        await refreshStatus();
      }
      return res;
    }
    return { success: false, error: "Desktop app required for native file import." };
  }, [refreshStatus]);

  return {
    loading,
    status,
    register,
    login,
    lock,
    exportProfile,
    importProfile,
    refreshStatus,
  };
}
