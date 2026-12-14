import { AnimatePresence, motion } from "framer-motion";
import { ArrowLeft, ArrowRight, CheckCircle2, Sparkles, X } from "lucide-react";
import React, { useEffect, useState } from "react";
import { useI18n } from "../i18n/useI18n";
import { NavCategory } from "../types/studio";

export interface OnboardingProgress {
  createdCard: boolean;
  movedToInProgress: boolean;
  openedSearch: boolean;
}

interface TourStep {
  nav: NavCategory;
  titleHe: string;
  bodyHe: string;
  usageHe: string;
  titleEn: string;
  bodyEn: string;
  usageEn: string;
}

const STEPS: TourStep[] = [
  { nav:"workspace", titleHe:"Workspace — סביבת העבודה", bodyHe:"זהו מרכז העבודה המשותף של הצוות. כאן מנהלים משימות, רעיונות, הערות וקטעי קוד בכרטיסים מסודרים.", usageHe:"צרו כרטיס חדש, כתבו תיאור, העבירו אותו בין לביצוע, בתהליך והושלם, והשתמשו בצ׳אט לשיתוף עדכונים.", titleEn:"Workspace — your team hub", bodyEn:"The shared workspace organizes tasks, ideas, notes and code cards.", usageEn:"Create a card, describe the work, move it through the board columns and use chat to coordinate." },
  { nav:"sync", titleHe:"Live Sync — סנכרון קבצים", bodyHe:"העמוד מחבר תיקייה מקומית לסנכרון בין מחשבים ומציג פעילות אחרונה.", usageHe:"בחרו תיקייה ייעודית, השאירו את Studio פועל ועקבו אחר פעולות הסנכרון. צרו Snapshot לפני שינויים משמעותיים.", titleEn:"Live Sync — shared files", bodyEn:"Connect a local folder and monitor file activity across computers.", usageEn:"Choose a dedicated folder, keep Studio running and create snapshots before major changes." },
  { nav:"comms", titleHe:"Voice & Screen — תקשורת", bodyHe:"כאן מתחברים לחברי הצוות, מנהלים שיחות קוליות ומשתפים מסך.", usageHe:"רעננו את רשימת המכשירים, התחברו לעמית, התחילו שיחה והשתמשו בכפתורי המיקרופון, ההשתקה ושיתוף המסך.", titleEn:"Voice & Screen — communication", bodyEn:"Connect teammates, make voice calls and share your screen.", usageEn:"Refresh peers, connect to a teammate, start a call and use the microphone and screen-share controls." },
  { nav:"vault", titleHe:"Code Vault — כספת קוד", bodyHe:"מקום מרכזי לשמירת קטעי קוד, פקודות ותבניות לשימוש חוזר.", usageHe:"הוסיפו פריט עם שם, שפה ותוכן. חפשו פריטים קיימים והעתיקו אותם לפרויקט לפי הצורך.", titleEn:"Code Vault — reusable code", bodyEn:"A central library for code snippets, commands and templates.", usageEn:"Add an item with a title, language and content, then find and copy it when needed." },
  { nav:"timeline", titleHe:"Timeline — היסטוריית Snapshots", bodyHe:"העמוד מציג נקודות שחזור שנשמרו עבור סביבת העבודה.", usageHe:"צרו Snapshot לפני שינוי גדול, הוסיפו הערה כדי לזהות אותו בהמשך ועיינו בהיסטוריה.", titleEn:"Timeline — snapshots", bodyEn:"Review saved restore points for your workspace.", usageEn:"Create a snapshot before major changes, add a note and review previous snapshots." },
  { nav:"devtools", titleHe:"Developer Tools — כלי פיתוח", bodyHe:"אזור לכלים המסייעים בתהליכי פיתוח, בדיקה ועבודה טכנית.", usageHe:"פתחו את הכלים הזמינים, בדקו את ההסברים של כל כלי והשתמשו בהם בהתאם לפרויקט.", titleEn:"Developer Tools", bodyEn:"A place for utilities that support development workflows.", usageEn:"Open an available utility, read its description and use it in the context of your project." },
  { nav:"settings", titleHe:"Settings — התאמה אישית", bodyHe:"כאן מגדירים שפה, ערכת נושא, התראות, אבטחה, רשת וביצועים.", usageHe:"עברו בין קטגוריות ההגדרות, שנו אפשרות אחת בכל פעם ושמרו על פרטי החשבון שלכם.", titleEn:"Settings — personalize Studio", bodyEn:"Configure language, theme, notifications, security, network and performance.", usageEn:"Browse the settings categories and change options to fit your workflow." },
  { nav:"diagnostics", titleHe:"Diagnostics — מצב המערכת", bodyHe:"עמוד האבחון מציג את מצב ה־Engine, החיבור, השירותים והודעות מערכת.", usageHe:"כאשר משהו לא עובד, בדקו תחילה את מצב השירותים ואת יומן האירועים. ניתן לנקות את היומן לאחר בדיקה.", titleEn:"Diagnostics — system health", bodyEn:"Inspect the Engine, connectivity, services and system messages.", usageEn:"When something fails, check service status and recent logs before troubleshooting." },
];

interface OnboardingTourProps {
  progress: OnboardingProgress;
  open: boolean;
  progress: { createdCard: boolean; movedToInProgress: boolean; openedSearch: boolean };
  onSelectNav: (nav: NavCategory) => void;
  onStepCompleteSound: () => void;
  onFinish: () => void;
}

export const OnboardingTour: React.FC<OnboardingTourProps> = ({ open, onSelectNav, onStepCompleteSound, onFinish }) => {
  const { language } = useI18n();
  const [index, setIndex] = useState(0);
  const rtl = language === "he";
  const step = STEPS[index];

  useEffect(() => {
    if (!open) { setIndex(0); return; }
    onSelectNav(STEPS[index].nav);
  }, [index, onSelectNav, open]);

  if (!open || !step) return null;
  const next = () => {
    onStepCompleteSound();
    if (index === STEPS.length - 1) onFinish();
    else setIndex((value) => Math.min(STEPS.length - 1, value + 1));
  };
  const previous = () => setIndex((value) => Math.max(0, value - 1));

  return (
    <AnimatePresence>
      <div className="fixed inset-0 z-[80] bg-black/55 backdrop-blur-[2px] flex items-end sm:items-center justify-center p-4">
        <motion.section key={index} initial={{ opacity:0, y:24, scale:.97 }} animate={{ opacity:1, y:0, scale:1 }} exit={{ opacity:0, y:12 }} dir={rtl ? "rtl" : "ltr"} className="w-full max-w-xl rounded-2xl border border-studio-accent/40 bg-[#111820] shadow-2xl p-6 space-y-5">
          <header className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-studio-accent text-xs font-mono"><Sparkles className="w-4 h-4"/> {rtl ? "סיור היכרות מלא" : "PRODUCT TOUR"} · {index + 1}/{STEPS.length}</div>
            <button onClick={onFinish} className="p-2 rounded-lg hover:bg-white/10 text-studio-muted" aria-label={rtl ? "סגירה" : "Close"}><X className="w-4 h-4"/></button>
          </header>
          <div className="space-y-3 min-h-[190px]">
            <h2 className="text-xl font-bold text-studio-text">{rtl ? step.titleHe : step.titleEn}</h2>
            <p className="text-sm leading-7 text-studio-muted">{rtl ? step.bodyHe : step.bodyEn}</p>
            <div className="rounded-xl border border-studio-accent/20 bg-studio-accent/10 p-4">
              <div className="text-xs font-semibold text-studio-accent mb-1">{rtl ? "איך משתמשים בעמוד?" : "HOW TO USE THIS PAGE"}</div>
              <p className="text-sm leading-6 text-studio-text">{rtl ? step.usageHe : step.usageEn}</p>
            </div>
          </div>
          <div className="flex items-center justify-between gap-3">
            <div className="flex gap-1">{STEPS.map((item, i) => <span key={item.nav} className={`h-1.5 rounded-full ${i === index ? "w-6 bg-studio-accent" : i < index ? "w-3 bg-studio-emerald" : "w-2 bg-white/20"}`}/>)}</div>
            <div className="flex gap-2">
              <button onClick={previous} disabled={index === 0} className="px-3 py-2 rounded-lg border border-white/10 text-sm text-studio-muted disabled:opacity-30">{rtl ? "הקודם" : "Back"}</button>
              <button onClick={next} className="px-4 py-2 rounded-lg bg-studio-accent text-studio-accentInk text-sm font-semibold flex items-center gap-2">{index === STEPS.length - 1 ? <><CheckCircle2 className="w-4 h-4"/>{rtl ? "סיום הסיור" : "Finish tour"}</> : <>{rtl ? "הבא" : "Next"} {rtl ? <ArrowLeft className="w-4 h-4"/> : <ArrowRight className="w-4 h-4"/>}</>}</button>
            </div>
          </div>
        </motion.section>
      </div>
    </AnimatePresence>
  );
};
