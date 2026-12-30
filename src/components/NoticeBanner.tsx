import { useEffect } from "react";
import { useUiStore } from "@/stores/uiStore";

const VISIBLE_MS = 4000;

/** Messaggio breve in basso, non bloccante; sparisce da solo. */
export function NoticeBanner() {
  const notice = useUiStore((s) => s.notice);
  const setNotice = useUiStore((s) => s.setNotice);

  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => setNotice(null), VISIBLE_MS);
    return () => clearTimeout(id);
  }, [notice, setNotice]);

  if (!notice) return null;
  return (
    <div
      role="status"
      className="fixed bottom-4 left-1/2 z-[60] -translate-x-1/2 max-w-[calc(100vw-2rem)] rounded-md border border-sidebar-border panel bg-rail px-4 py-2.5 text-[13px] font-semibold text-rail-foreground shadow-[0_8px_22px_rgb(16_20_42/0.22)]"
    >
      {notice}
    </div>
  );
}
