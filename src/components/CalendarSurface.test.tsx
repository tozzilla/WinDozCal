import { QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it } from "vitest";
import { queryClient } from "@/providers/queries";
import { useUiStore } from "@/stores/uiStore";
import { CalendarSurface } from "./CalendarSurface";

(globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

it("la rotella cambia mese nella vista Mese e non nella Settimana", async () => {
  useUiStore.setState({ view: "month", currentDate: new Date(2026, 9, 6) });
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(<QueryClientProvider client={queryClient}><CalendarSurface /></QueryClientProvider>));
  const scroll = (deltaY: number) =>
    act(() => void host.querySelector(".grid > div")!.dispatchEvent(new WheelEvent("wheel", { deltaY, bubbles: true })));
  const month = () => useUiStore.getState().currentDate.getMonth();
  scroll(120);
  expect(month()).toBe(10);
  await act(async () => useUiStore.setState({ view: "week" }));
  const before = useUiStore.getState().currentDate;
  scroll(120);
  expect(useUiStore.getState().currentDate).toBe(before);
  act(() => root.unmount());
  host.remove();
});
