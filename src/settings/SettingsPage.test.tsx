import { QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it } from "vitest";
import { queryClient } from "@/providers/queries";
import { SettingsPage } from "./SettingsPage";

(globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

it("le impostazioni si aprono su Generale", async () => {
  const host = document.createElement("div");
  const root = createRoot(host);
  await act(async () => root.render(<QueryClientProvider client={queryClient}><SettingsPage /></QueryClientProvider>));
  expect(host.querySelector("nav [aria-current=page]")?.textContent).toBe("Generale");
  act(() => root.unmount());
});
