import { setLanguage } from "@/i18n";
import { setTimeFormat } from "@/utils/timeFormat";

// I test cercano i testi italiani: lingua di sistema e lingua attiva fissate a `it` (ADR 022).
Object.defineProperty(window.navigator, "languages", { value: ["it-IT"], configurable: true });
Object.defineProperty(window.navigator, "language", { value: "it-IT", configurable: true });
setLanguage("it");
// Le ore attese sono a 24 ore, qualunque sia il formato della macchina (ADR 026).
setTimeFormat("24h");
