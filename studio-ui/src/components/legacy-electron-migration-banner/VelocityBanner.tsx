import React, { useRef, useState } from "react";
import "./velocity.css";

const DISMISS_KEY = "ra_velocity_beta_dismissed";
const SESSION_KEY = "ra_velocity_beta_remind_next_session";

type Flavor = "Installer" | "Setup";
declare global {
  interface Window { velocityDownload: (kind: Flavor) => Promise<void> }
}

export function VelocityBanner({ language }: { language: "he" | "en" }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [dismissed, dismiss] = useState(() => sessionStorage.getItem(SESSION_KEY) === "1" || localStorage.getItem(DISMISS_KEY) === "1");
  const [flavor, select] = useState<Flavor>("Installer");
  const [failed, fail] = useState(false);
  const he = language === "he";
  const t = (a: string, b: string) => he ? a : b;
  if (dismissed || typeof window.velocityDownload !== "function") return null;
  const title = <div className="vel-identity" dir="ltr"><i aria-hidden="true" /><div><strong>R&amp;A Studio Velocity</strong><small>v1.0.0-beta.1 · Windows x64</small></div></div>;
  const download = t("הורדה","Download");
  return <aside className="vel-banner" dir={he ? "rtl" : "ltr"}>
    <button type="button" className="vel-x" aria-label={t("סגירה","Dismiss")} onClick={() => { localStorage.setItem(DISMISS_KEY, "1"); dismiss(true); }}>×</button>
    {title}
    <p>{t("בנינו את הסטודיו מחדש ב־Rust. אפשר לנסות את הבטא לצד האלפא.","Rebuilt in Rust. Try the beta alongside your Alpha installation.")}</p>
    <footer>
      <button type="button" onClick={() => dialog.current?.showModal()}>{download}</button>
      <button type="button" className="vel-back" onClick={() => { sessionStorage.setItem(SESSION_KEY, "1"); dismiss(true); }}>
        {t("הישאר בגרסה הנוכחית", "Stay on Current Version")}
      </button>
    </footer>
    <dialog onKeyDown={event => event.stopPropagation()} ref={dialog} aria-labelledby="vel-heading" onClose={() => fail(false)}>
      {title}
      <h2 id="vel-heading">{t("אותו סטודיו, מנוע חדש","The studio, rebuilt")}</h2>
      <p>{t("ממשק GPUI מצייר ישירות בכרטיס הגרפי. אין מנוע דפדפן ברקע. בבדיקת מנוחה נמדדו כ־26 MiB של זיכרון פרטי ופחות מ־0.1% מעבד.","GPUI renders directly on the GPU without a browser engine. Idle tests recorded about 26 MiB private memory and under 0.1% CPU.")}</p>
      <p>{t("הצפנת AES-256-GCM, הגנת מפתחות של Windows וערוץ עמיתים מוצפן. לסנכרון נדרשת בטא בשני המחשבים.","AES-256-GCM storage, Windows key protection and encrypted peer traffic. Both peers need the beta to sync.")}</p>
      <label>{t("בחירת מתקין","Choose installer")}
        <select dir="ltr" value={flavor} onChange={e => {select(e.currentTarget.value === "Setup" ? "Setup" : "Installer"); fail(false)}}>
          <option value="Installer">Installer.exe</option><option value="Setup">Setup.exe</option>
        </select>
      </label>
      <p>{flavor === "Installer" ? t("מתקין מונפש עם מסך פתיחה והשוואת ביצועים","Animated introduction with performance comparison") : t("מתקין Windows רגיל וקל","Lightweight standard Windows setup")}</p>
      {failed && <p role="alert">{t("לא ניתן לפתוח את הקישור. נסו שוב מאוחר יותר.","Could not open the link. Try again later.")}</p>}
      <footer><button type="button" onClick={() => void window.velocityDownload(flavor).catch(() => fail(true))}>{download} ↗</button>
      <button type="button" className="vel-back" onClick={() => dialog.current?.close()}>{t("חזרה","Back")}</button></footer>
    </dialog>
  </aside>
}
