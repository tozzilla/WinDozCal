import { useEffect } from "react";
import { usePreferences, useSystemTimeFormat } from "@/providers/queries";
import { setTimeFormat } from "@/utils/timeFormat";

/** Applica il formato orario delle impostazioni (ADR 026); `system` è quello di Windows, chiesto al backend. */
export function useTimeFormatSync() {
  const { time_format } = usePreferences();
  const { data: system } = useSystemTimeFormat();
  const resolved = time_format === "system" ? system : time_format;
  useEffect(() => {
    // Finché il backend non risponde resta il formato corrente.
    if (resolved) setTimeFormat(resolved);
  }, [resolved]);
}
