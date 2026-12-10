import { useEffect, useState } from "react";
import { ThemeMode } from "../types/studio";

export type { ThemeMode };

const STORAGE_KEY = "ra_studio_theme_mode_v3";

function isValidTheme(val: string | null): val is ThemeMode {
  return val === "dark" || val === "system" || val === "light";
}

export function useSystemTheme(overrideMode?: ThemeMode) {
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => {
    if (overrideMode) return overrideMode;
    const saved = localStorage.getItem(STORAGE_KEY);
    return isValidTheme(saved) ? saved : "dark";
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
      document.documentElement.classList.remove("ra-special");
    };

    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [activeMode, overrideMode, themeMode]);

  const cycleTheme = () => {
    setThemeMode((prev) => (prev === "dark" ? "light" : prev === "light" ? "system" : "dark"));
  };

  return { themeMode: activeMode, setThemeMode, cycleTheme };
}
