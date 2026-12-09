import { useEffect, useState } from "react";

export type ThemeMode = "system" | "dark" | "light";

const STORAGE_KEY = "ra_studio_theme_mode";

export function useSystemTheme(overrideMode?: ThemeMode) {
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => {
    if (overrideMode) return overrideMode;
    const saved = localStorage.getItem(STORAGE_KEY) as ThemeMode | null;
    return saved === "dark" || saved === "light" || saved === "system" ? saved : "system";
  });

  const activeMode = overrideMode ?? themeMode;

  useEffect(() => {
    if (!overrideMode) {
      localStorage.setItem(STORAGE_KEY, themeMode);
    }

    const media = window.matchMedia("(prefers-color-scheme: dark)");

    const apply = () => {
      const useDark = activeMode === "dark" || (activeMode === "system" && media.matches);
      document.documentElement.classList.toggle("dark", useDark);
    };

    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [activeMode, overrideMode, themeMode]);

  const cycleTheme = () => {
    setThemeMode((prev) => (prev === "system" ? "dark" : prev === "dark" ? "light" : "system"));
  };

  return { themeMode: activeMode, setThemeMode, cycleTheme };
}
