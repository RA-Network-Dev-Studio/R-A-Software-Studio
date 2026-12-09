import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { Language, TRANSLATIONS, TranslationKey } from "./translations";

const LANG_STORAGE_KEY = "ra_studio_language";

interface I18nContextValue {
  language: Language;
  dir: "rtl" | "ltr";
  setLanguage: (lang: Language) => void;
  t: (key: TranslationKey) => string;
}

const I18nContext = createContext<I18nContextValue | null>(null);

export const I18nProvider: React.FC<{ initialLanguage?: Language; children: React.ReactNode }> = ({
  initialLanguage,
  children,
}) => {
  const [language, setLanguageState] = useState<Language>(() => {
    if (initialLanguage) return initialLanguage;
    const saved = localStorage.getItem(LANG_STORAGE_KEY);
    return saved === "en" || saved === "he" ? saved : "he";
  });

  const activeLang = initialLanguage ?? language;
  const dir: "rtl" | "ltr" = activeLang === "he" ? "rtl" : "ltr";

  useEffect(() => {
    if (!initialLanguage) {
      localStorage.setItem(LANG_STORAGE_KEY, language);
    }
    document.documentElement.lang = activeLang;
    document.documentElement.dir = dir;
  }, [activeLang, dir, initialLanguage, language]);

  const setLanguage = useCallback((lang: Language) => {
    setLanguageState(lang);
  }, []);

  const t = useCallback(
    (key: TranslationKey): string => {
      return TRANSLATIONS[activeLang][key] ?? TRANSLATIONS.en[key];
    },
    [activeLang]
  );

  const value = useMemo(
    () => ({ language: activeLang, dir, setLanguage, t }),
    [activeLang, dir, setLanguage, t]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n must be used inside I18nProvider");
  return ctx;
}
