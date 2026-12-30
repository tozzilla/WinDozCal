import { useEffect } from "react";
import { useUiStore } from "@/stores/uiStore";

/**
 * Applica a <html> la classe `dark` secondo il tema scelto (`system` segue `prefers-color-scheme`)
 * e la classe `glass` se le trasparenze sono attive e Windows non chiede di ridurle (ADR 025).
 */
export function useTheme() {
  const theme = useUiStore((s) => s.theme);
  const glass = useUiStore((s) => s.glass);

  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && media.matches));
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);

  useEffect(() => {
    const media = window.matchMedia("(prefers-reduced-transparency: reduce)");
    const apply = () => document.documentElement.classList.toggle("glass", glass && !media.matches);
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [glass]);
}
