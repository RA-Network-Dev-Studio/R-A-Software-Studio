import { useCallback, useEffect, useState } from "react";
import { AuthStatus, DecryptedIdentity } from "../types/studio";

const BROWSER_VAULT_KEY = "ra_studio_browser_vault_v2";
const BROWSER_KEEP_KEY = "ra_studio_browser_session_v2";

interface BrowserVaultRecord {
  username: string;
  password: string;
  createdAt: number;
  avatarDataUrl?: string | null;
  bannerDataUrl?: string | null;
}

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
          const parsed = JSON.parse(raw) as BrowserVaultRecord;
          const unlocked: DecryptedIdentity | null = keep
            ? {
                username: parsed.username,
                identityKeyHex: "browser-dev-key",
                createdAt: parsed.createdAt,
                avatarDataUrl: parsed.avatarDataUrl ?? null,
                bannerDataUrl: parsed.bannerDataUrl ?? null,
              }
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

      const identity: DecryptedIdentity = {
        username: username.trim(),
        identityKeyHex: "browser-dev-key",
        createdAt: Date.now(),
        avatarDataUrl: null,
        bannerDataUrl: null,
      };
      const record: BrowserVaultRecord = {
        username: identity.username,
        password,
        createdAt: identity.createdAt,
        avatarDataUrl: null,
        bannerDataUrl: null,
      };
      localStorage.setItem(BROWSER_VAULT_KEY, JSON.stringify(record));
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
    if (!raw) return { success: false, error: "NO_VAULT" };
    const parsed = JSON.parse(raw) as BrowserVaultRecord;
    if (parsed.password !== password) return { success: false, error: "INVALID_PASSWORD" };
    if (keepSignedIn) localStorage.setItem(BROWSER_KEEP_KEY, "1");
    else localStorage.removeItem(BROWSER_KEEP_KEY);

    const identity: DecryptedIdentity = {
      username: parsed.username,
      identityKeyHex: "browser-dev-key",
      createdAt: parsed.createdAt,
      avatarDataUrl: parsed.avatarDataUrl ?? null,
      bannerDataUrl: parsed.bannerDataUrl ?? null,
    };
    setStatus((prev) => ({ ...prev, autoUnlocked: true, identity }));
    return { success: true, identity };
  }, []);

  const updateProfile = useCallback(
    async (updates: {
      username?: string;
      avatarDataUrl?: string | null;
      bannerDataUrl?: string | null;
    }) => {
      if (window.studioBridge) {
        const res = await window.studioBridge.authUpdateProfile(updates);
        if (res.success && res.identity) {
          setStatus((prev) => ({
            ...prev,
            savedUsername: res.identity!.username,
            identity: res.identity!,
          }));
        }
        return res;
      }

      const raw = localStorage.getItem(BROWSER_VAULT_KEY);
      if (!raw) return { success: false, error: "NO_VAULT" };
      const parsed = JSON.parse(raw) as BrowserVaultRecord;
      const nextUsername = updates.username !== undefined ? updates.username.trim() : parsed.username;
      if (nextUsername.length < 2) return { success: false, error: "USERNAME_TOO_SHORT" };

      const updated: BrowserVaultRecord = {
        ...parsed,
        username: nextUsername,
        avatarDataUrl:
          updates.avatarDataUrl !== undefined ? updates.avatarDataUrl : parsed.avatarDataUrl,
        bannerDataUrl:
          updates.bannerDataUrl !== undefined ? updates.bannerDataUrl : parsed.bannerDataUrl,
      };
      localStorage.setItem(BROWSER_VAULT_KEY, JSON.stringify(updated));
      const identity: DecryptedIdentity = {
        username: updated.username,
        identityKeyHex: "browser-dev-key",
        createdAt: updated.createdAt,
        avatarDataUrl: updated.avatarDataUrl ?? null,
        bannerDataUrl: updated.bannerDataUrl ?? null,
      };
      setStatus((prev) => ({ ...prev, savedUsername: identity.username, identity }));
      return { success: true, identity };
    },
    []
  );

  const changePassword = useCallback(async (currentPassword: string, newPassword: string) => {
    if (window.studioBridge) {
      return window.studioBridge.authChangePassword(currentPassword, newPassword);
    }

    const raw = localStorage.getItem(BROWSER_VAULT_KEY);
    if (!raw) return { success: false, error: "NO_VAULT" };
    const parsed = JSON.parse(raw) as BrowserVaultRecord;
    if (parsed.password !== currentPassword) return { success: false, error: "INVALID_PASSWORD" };
    if (newPassword.length < 6) return { success: false, error: "PASSWORD_TOO_SHORT" };
    localStorage.setItem(BROWSER_VAULT_KEY, JSON.stringify({ ...parsed, password: newPassword }));
    return { success: true };
  }, []);

  const deleteProfile = useCallback(async (currentPassword: string) => {
    if (window.studioBridge) {
      const res = await window.studioBridge.authDeleteProfile(currentPassword);
      if (res.success) {
        setStatus({
          hasVault: false,
          savedUsername: null,
          keepSignedInAvailable: true,
          autoUnlocked: false,
          identity: null,
        });
      }
      return res;
    }

    const raw = localStorage.getItem(BROWSER_VAULT_KEY);
    if (!raw) return { success: false, error: "NO_VAULT" };
    const parsed = JSON.parse(raw) as BrowserVaultRecord;
    if (parsed.password !== currentPassword) return { success: false, error: "INVALID_PASSWORD" };
    localStorage.removeItem(BROWSER_VAULT_KEY);
    localStorage.removeItem(BROWSER_KEEP_KEY);
    setStatus({
      hasVault: false,
      savedUsername: null,
      keepSignedInAvailable: true,
      autoUnlocked: false,
      identity: null,
    });
    return { success: true };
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
    if (window.studioBridge) return window.studioBridge.authExportProfile();
    return { success: false, error: "Desktop app required for native file export." };
  }, []);

  const importProfile = useCallback(async () => {
    if (window.studioBridge) {
      const res = await window.studioBridge.authImportProfile();
      if (res.success) await refreshStatus();
      return res;
    }
    return { success: false, error: "Desktop app required for native file import." };
  }, [refreshStatus]);

  return {
    loading,
    status,
    register,
    login,
    updateProfile,
    changePassword,
    deleteProfile,
    lock,
    exportProfile,
    importProfile,
    refreshStatus,
  };
}
