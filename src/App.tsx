import { AppShell } from "./app/layout/AppShell";
import { NAV_ITEMS } from "./app/navigation/nav-items";
import { AppProviders } from "./app/providers/AppProviders";
import { ModulePlaceholder } from "./features/placeholder/ModulePlaceholder";
import { SettingsPage } from "./features/settings/SettingsPage";
import { TodayPage } from "./features/today/TodayPage";
import { UpcomingPage } from "./features/upcoming/UpcomingPage";
import { useUiStore } from "./stores/ui-store";

function ActiveScreen() {
  const activeRoute = useUiStore((s) => s.activeRoute);

  if (activeRoute === "today") {
    return <TodayPage />;
  }
  if (activeRoute === "upcoming") {
    return <UpcomingPage />;
  }
  if (activeRoute === "settings") {
    return <SettingsPage />;
  }

  const currentItem = NAV_ITEMS.find((item) => item.id === activeRoute) ?? NAV_ITEMS[0];
  return <ModulePlaceholder item={currentItem} />;
}

export function App() {
  return (
    <AppProviders>
      <AppShell>
        <ActiveScreen />
      </AppShell>
    </AppProviders>
  );
}

export default App;
