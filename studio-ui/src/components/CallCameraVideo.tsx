import { useEffect, useRef } from "react";

export const cameraLabels = {
  en: {
    start: "Turn camera on",
    stop: "Turn camera off",
    busy: "Starting camera",
    unavailable: "Camera requires an active call with an updated peer",
    failed: "Video could not start or stay connected. Check camera access and try again.",
    local: "Your camera",
    remote: "Teammate’s camera",
  },
  he: {
    start: "הפעל מצלמה",
    stop: "כבה מצלמה",
    busy: "המצלמה נפתחת",
    unavailable: "המצלמה זמינה בשיחה פעילה כשלשני הצדדים יש גרסה מעודכנת",
    failed: "לא הצלחנו להפעיל את הווידאו או לשמור על החיבור. בדקו את הרשאות המצלמה ונסו שוב.",
    local: "המצלמה שלך",
    remote: "המצלמה של העמית",
  },
};

export function CallCameraVideo({ stream, label, local }: { stream: MediaStream; label: string; local?: boolean }) {
  const videoRef = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const video = videoRef.current;
    if (!video) return;
    video.srcObject = stream;
    return () => { video.srcObject = null; };
  }, [stream]);

  return (
    <figure className="min-w-0 overflow-hidden rounded-xl border border-white/10 bg-black">
      <video
        ref={videoRef}
        autoPlay
        muted
        playsInline
        aria-label={label}
        className={`aspect-video w-full object-contain ${local ? "-scale-x-100" : ""}`}
      />
      <figcaption className="px-3 py-2 text-[12px] text-studio-muted">{label}</figcaption>
    </figure>
  );
}
