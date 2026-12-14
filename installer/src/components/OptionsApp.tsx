import { motion } from "framer-motion";
import { ArrowDownToLine, CheckCircle2, CircleAlert, History, Loader2, RefreshCw, ShieldCheck, Trash2, Wrench, X } from "lucide-react";
import React, { useState } from "react";
import raLogo from "../assets/ra-logo.png";
import { MaintenanceResult } from "../types/installer";

type Action = "update" | "repair" | "rollback" | "uninstall" | null;

const cards = [
  { id: "update" as const, icon: RefreshCw, title: "עדכון לגרסה האחרונה", description: "בדיקת הגרסה העדכנית ב־GitHub, אימות תקינות קובץ ההתקנה והפעלת העדכון.", accent: "text-sky-300", badge: "UPDATE" },
  { id: "repair" as const, icon: Wrench, title: "תיקון התקנה", description: "סריקת קובצי התוכנה והשוואתם לחבילת המקור. קבצים חסרים או פגומים ישוחזרו.", accent: "text-emerald-300", badge: "REPAIR" },
  { id: "rollback" as const, icon: History, title: "חזרה לגרסה קודמת", description: "שחזור קובצי ההתקנה מגיבוי שנוצר לפני עדכון מאומת. זמין לאחר עדכון שבוצע דרך Options.", accent: "text-amber-300", badge: "ROLLBACK" },
  { id: "uninstall" as const, icon: Trash2, title: "הסרת התוכנה", description: "הסרת קובצי R&A Studio, קיצורי הדרך והרישום של התוכנה ב־Windows.", accent: "text-rose-300", badge: "REMOVE" },
];

export const OptionsApp: React.FC = () => {
  const [action, setAction] = useState<Action>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<MaintenanceResult | null>(null);

  const run = async (selected: Exclude<Action, null>) => {
    if (busy) return;
    setAction(selected);
    setResult(null);
    setBusy(true);
    try {
      const bridge = window.installerBridge;
      if (!bridge) throw new Error("The maintenance bridge is unavailable.");
      const response = selected === "update"
        ? await bridge.checkForUpdate()
        : selected === "repair"
          ? await bridge.repairInstallation()
          : selected === "rollback"
            ? await bridge.rollbackInstallation()
            : await bridge.uninstallInstallation();
      setResult(response);
    } catch (error) {
      setResult({ success: false, message: error instanceof Error ? error.message : "The operation failed." });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div dir="rtl" lang="he" className="w-screen h-screen p-2 bg-transparent select-none text-right">
      <motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }}
        className="w-full h-full rounded-2xl bg-[#0D0F12] border border-white/10 shadow-2xl flex flex-col overflow-hidden">
        <header className="drag-region h-12 px-5 border-b border-white/[0.08] bg-[#14171C] flex items-center justify-between shrink-0">
          <div className="flex items-center gap-2.5">
            <img src={raLogo} alt="R&A" className="w-6 h-6 rounded-md border border-white/15 object-cover" />
            <span className="text-[12.5px] font-semibold text-[#ECF0F6]">R&amp;A Software Studio</span>
            <span className="font-mono text-[9px] tracking-wider px-1.5 py-0.5 rounded bg-[#5B9BD5]/15 border border-[#5B9BD5]/35 text-[#7BB3E8]">OPTIONS</span>
          </div>
          <div className="no-drag flex items-center gap-1">
            <button onClick={() => window.installerBridge?.minimizeWindow()} aria-label="Minimize" className="h-7 w-7 rounded-md hover:bg-white/10 text-slate-400">—</button>
            <button onClick={() => window.installerBridge?.closeWindow()} aria-label="Close" className="h-7 w-7 rounded-md hover:bg-rose-500/20 text-slate-400 hover:text-rose-300"><X className="w-4 h-4 mx-auto" /></button>
          </div>
        </header>

        <main dir="rtl" className="flex-1 min-h-0 p-7 overflow-y-auto studio-grid-bg text-right">
          <div className="mb-6">
            <div className="flex items-center gap-2 text-[10px] font-mono tracking-[0.2em] text-[#7BB3E8] mb-2"><ShieldCheck className="w-3.5 h-3.5" /> MAINTENANCE CENTER</div>
            <h1 className="text-[23px] font-semibold tracking-tight text-[#ECF0F6]">ניהול ותחזוקת התוכנה</h1>
            <p className="text-[12.5px] text-[#96A2B2] mt-1">בחר פעולה לביצוע. קבצים אישיים שאינם שייכים להתקנה נשמרים.</p>
          </div>

          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
            {cards.map((card, index) => {
              const Icon = card.icon;
              const selected = action === card.id;
              return (
                <motion.button key={card.id} type="button" whileHover={{ y: -3 }} whileTap={{ scale: 0.985 }}
                  disabled={busy} onClick={() => void run(card.id)}
                  className={`min-h-[205px] p-4 rounded-2xl border text-left flex flex-col items-start transition-all disabled:opacity-60 ${selected ? "border-[#5B9BD5]/60 bg-[#5B9BD5]/[0.10]" : "border-white/10 bg-[#14171C] hover:bg-[#191E26] hover:border-white/20"}`}>
                  <div className="w-full flex items-center justify-between mb-5">
                    <span className="text-[9px] font-mono tracking-[0.18em] text-slate-500">{card.badge}</span>
                    <span className={`w-9 h-9 rounded-xl bg-white/[0.05] flex items-center justify-center ${card.accent}`}><Icon className="w-[18px] h-[18px]" /></span>
                  </div>
                  <h2 className="text-[14px] font-semibold text-[#ECF0F6] mb-2">{card.title}</h2>
                  <p className="text-[11px] leading-[1.65] text-[#96A2B2]">{card.description}</p>
                  <div className="mt-auto pt-4 text-[10px] font-semibold text-[#7BB3E8]">{busy && selected ? <Loader2 className="w-4 h-4 animate-spin" /> : "התחל ←"}</div>
                </motion.button>
              );
            })}
          </div>

          <section className="mt-5 rounded-2xl border border-white/10 bg-[#14171C] p-4 min-h-[105px]">
            <div className="flex items-center gap-2 mb-2">
              {busy ? <Loader2 className="w-4 h-4 text-sky-300 animate-spin" /> : result?.success ? <CheckCircle2 className="w-4 h-4 text-emerald-300" /> : result ? <CircleAlert className="w-4 h-4 text-rose-300" /> : <ShieldCheck className="w-4 h-4 text-slate-500" />}
              <span className="text-[11px] font-semibold text-[#ECF0F6]">{busy ? "הפעולה מתבצעת..." : result ? (result.success ? "הפעולה הושלמה" : "הפעולה לא הושלמה") : "סטטוס מערכת"}</span>
            </div>
            <p className="text-[11.5px] leading-relaxed text-[#96A2B2]">{busy ? "אנא המתן ואל תסגור את החלון." : result?.message || "בחר אחת מהפעולות למעלה כדי לבדוק עדכונים, לתקן את ההתקנה או להסיר את התוכנה."}</p>
            {result?.details?.length ? <div className="mt-2 max-h-16 overflow-y-auto text-[10px] font-mono text-slate-500">{result.details.slice(0, 12).map((item) => <div key={item}>{item}</div>)}</div> : null}
          </section>

          <div className="mt-4 flex items-center justify-center gap-2 text-[9.5px] text-slate-600"><ShieldCheck className="w-3 h-3" /> הפעולות מוגבלות לקובצי ההתקנה והרישום של R&amp;A Studio</div>
        </main>
      </motion.div>
    </div>
  );
};
