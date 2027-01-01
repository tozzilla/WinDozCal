import { QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { calendarService } from "@/providers/calendarService";
import { keys, queryClient } from "@/providers/queries";
import { DEFAULT_SETTINGS } from "@/types";
import { getTimeFormat, setTimeFormat } from "@/utils/timeFormat";
import { useTimeFormatSync } from "./useTimeFormatSync";

(globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 0)); });

afterEach(() => {
  setTimeFormat("24h");
  queryClient.clear();
  vi.restoreAllMocks();
});

describe("useTimeFormatSync", () => {
  it("system segue Windows, la scelta esplicita prevale", async () => {
    vi.spyOn(calendarService, "systemTimeFormat").mockResolvedValue("12h");
    queryClient.setQueryData(keys.settings, DEFAULT_SETTINGS);
    const Probe = () => (useTimeFormatSync(), null);
    const root = createRoot(document.createElement("div"));
    act(() => root.render(<QueryClientProvider client={queryClient}><Probe /></QueryClientProvider>));
    for (let i = 0; i < 50 && getTimeFormat() !== "12h"; i++) await flush();
    expect(getTimeFormat()).toBe("12h");
    act(() => void queryClient.setQueryData(keys.settings, { ...DEFAULT_SETTINGS, time_format: "24h" }));
    await flush();
    expect(getTimeFormat()).toBe("24h");
    act(() => root.unmount());
  });
});
