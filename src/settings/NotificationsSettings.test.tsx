import { QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";
import { calendarService } from "@/providers/calendarService";
import { queryClient } from "@/providers/queries";
import { NotificationsSettings } from "./NotificationsSettings";

(globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 0)); });

it("salva il promemoria predefinito come numero e Nessuno come null", async () => {
  const spy = vi.spyOn(calendarService, "updateSettings");
  const host = document.createElement("div");
  const root = createRoot(host);
  act(() => root.render(<QueryClientProvider client={queryClient}><NotificationsSettings /></QueryClientProvider>));
  const select = () => host.querySelector<HTMLSelectElement>("select");
  for (let i = 0; i < 50 && !select(); i++) await flush();
  expect([...select()!.options].map((o) => o.textContent)).toEqual(["Nessuno", "5 minuti prima", "10 minuti prima", "15 minuti prima", "30 minuti prima"]);
  for (const [value, saved] of [["10", 10], ["", null]] as const) {
    act(() => {
      select()!.value = value;
      select()!.dispatchEvent(new Event("change", { bubbles: true }));
    });
    for (let i = 0; i < 50 && (select()!.disabled || spy.mock.lastCall?.[0].default_reminder !== saved); i++) await flush();
    expect(spy.mock.lastCall![0].default_reminder).toBe(saved);
  }
  act(() => root.unmount());
  spy.mockRestore();
});
