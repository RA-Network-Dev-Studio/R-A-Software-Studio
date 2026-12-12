import { useCallback, useEffect, useState } from "react";
import { AuthStatus } from "../types/studio";

const EMPTY_STATUS: AuthStatus = {
  hasVault: false,
  savedUsername: null,
  keepSignedInAvailable: false,
  autoUnlocked: false,
  identity: null,
};

const DESKTOP_ONLY = {
  success: false,
  error: "DESKTOP_APP_REQUIRED",
} as const;

export function useAuthVault() {
  const [loading, setLoading] = useState(true);
  const [status, setStatus] = useState<AuthStatus>(EMPTY_STATUS);

  const refreshStatus = useCallback(async () => {
    setLoading(true);
    try {
      if (!window.studioBridge) {
        // Never store credentials in browser storage. The browser build is a
        // preview only; all identity operations must go through Electron IPC.
        setStatus(EMPTY_STATUS);
        return;
      }
      const result = await window.studioBridge.authGetStatus();
      setStatus(result);
    } catch {
      setStatus(EMPTY_STATUS);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  const register = useCallback(async (username: string, password: string, keepSignedIn: boolean) => {
    if (!window.studioBridge) return DESKTOP_ONLY;
    const result = await window.studioBridge.authRegister(username, password, keepSignedIn);
    if (result.success && result.identity) {
      setStatus({
        hasVault: true,
        savedUsername: result.identity.username,
        keepSignedInAvailable: true,
        autoUnlocked: true,
        identity: result.identity,
      });
    }
    return result;
  }, []);

  const login = useCallback(async (password: string, keepSignedIn: boolean) => {
    if (!window.studioBridge) return DESKTOP_ONLY;
    const result = await window.studioBridge.authLogin(password, keepSignedIn);
    if (result.success && result.identity) {
      setStatus((previous) => ({
        ...previous,
        autoUnlocked: true,
        identity: result.identity ?? null,
      }));
    }
    return result;
  }, []);

  const updateProfile = useCallback(async (updates: {
    username?: string;
    avatarDataUrl?: string | null;
    bannerDataUrl?: string | null;
  }) => {
    if (!window.studioBridge) return DESKTOP_ONLY;
    const result = await window.studioBridge.authUpdateProfile(updates);
    if (result.success && result.identity) {
      setStatus((previous) => ({
        ...previous,
        savedUsername: result.identity!.username,
        identity: result.identity!,
      }));
    }
    return result;
  }, []);

  const changePassword = useCallback(async (currentPassword: string, newPassword: string) => {
    if (!window.studioBridge) return DESKTOP_ONLY;
    return window.studioBridge.authChangePassword(currentPassword, newPassword);
  }, []);

  const deleteProfile = useCallback(async (currentPassword: string) => {
    if (!window.studioBridge) return DESKTOP_ONLY;
    const result = await window.studioBridge.authDeleteProfile(currentPassword);
    if (result.success) setStatus(EMPTY_STATUS);
    return result;
  }, []);

  const lock = useCallback(async () => {
    if (!window.studioBridge) {
      setStatus((previous) => ({ ...previous, autoUnlocked: false, identity: null }));
      return;
    }
    await window.studioBridge.authLock();
    setStatus((previous) => ({ ...previous, autoUnlocked: false, identity: null }));
  }, []);

  const exportProfile = useCallback(async () => {
    if (!window.studioBridge) return DESKTOP_ONLY;
    return window.studioBridge.authExportProfile();
  }, []);

  const importProfile = useCallback(async () => {
    if (!window.studioBridge) return DESKTOP_ONLY;
    const password = window.prompt("Enter the password for the encrypted profile you are importing.");
    if (password === null) return { success: false, canceled: true };
    if (!password || password.length > 1024) return { success: false, error: "PASSWORD_REQUIRED" };
    const result = await window.studioBridge.authImportProfile(password);
    if (result.success) await refreshStatus();
    return result;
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
