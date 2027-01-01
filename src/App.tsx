import { QueryClientProvider } from "@tanstack/react-query";
import { WelcomeScreen } from "@/accounts/WelcomeScreen";
import { CalendarSurface } from "@/components/CalendarSurface";
import { Header } from "@/components/Header";
import { NoticeBanner } from "@/components/NoticeBanner";
import { SearchPanel } from "@/components/SearchPanel";
import { UpdateBanner } from "@/components/UpdateBanner";
import { Sidebar } from "@/components/Sidebar";
import { EventEditor } from "@/events/EventEditor";
import { QuickAdd } from "@/events/QuickAdd";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { useLanguageSync } from "@/hooks/useLanguageSync";
import { useTheme } from "@/hooks/useTheme";
import { useTimeFormatSync } from "@/hooks/useTimeFormatSync";
import { useTrayEvents } from "@/hooks/useTrayEvents";
import { queryClient, useAccounts } from "@/providers/queries";
import { SettingsPage } from "@/settings/SettingsPage";
import { useUiStore } from "@/stores/uiStore";

function Shell() {
  useTheme();
  useLanguageSync();
  useTimeFormatSync();
  useKeyboardShortcuts();
  useTrayEvents();
  const settingsOpen = useUiStore((s) => s.settingsOpen);
  const { data: accounts, isPending } = useAccounts();

  if (isPending) return null;
  if (accounts?.length === 0) return <WelcomeScreen />;
  if (settingsOpen) return <SettingsPage />;

  return (
    <div className="flex h-full">
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <UpdateBanner />
        <Header />
        <CalendarSurface />
      </div>
      <EventEditor />
      <QuickAdd />
      <SearchPanel />
    </div>
  );
}

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <Shell />
      <NoticeBanner />
    </QueryClientProvider>
  );
}
