import { AppShell } from "./app/layout/AppShell";
import { NAV_ITEMS } from "./app/navigation/nav-items";
import { AppProviders } from "./app/providers/AppProviders";
import { CalendarPage } from "./features/calendar/CalendarPage";
import { HabitsPage } from "./features/habits/HabitsPage";
import { HistoryPage } from "./features/history/HistoryPage";
import { InboxPage } from "./features/inbox/InboxPage";
import { JournalPage } from "./features/journal/JournalPage";
import { NotesPage } from "./features/notes/NotesPage";
import { AreasPage } from "./features/organization/AreasPage";
import { GoalsPage } from "./features/organization/GoalsPage";
import { ProjectsPage } from "./features/organization/ProjectsPage";
import { ModulePlaceholder } from "./features/placeholder/ModulePlaceholder";
import { PlansPage } from "./features/plans/PlansPage";
import { RecurringPage } from "./features/recurrence/RecurringPage";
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
  if (activeRoute === "calendar") {
    return <CalendarPage />;
  }
  if (activeRoute === "recurring") {
    return <RecurringPage />;
  }
  if (activeRoute === "habits") {
    return <HabitsPage />;
  }
  if (activeRoute === "inbox") {
    return <InboxPage />;
  }
  if (activeRoute === "goals") {
    return <GoalsPage />;
  }
  if (activeRoute === "projects") {
    return <ProjectsPage />;
  }
  if (activeRoute === "areas") {
    return <AreasPage />;
  }
  if (activeRoute === "plans") {
    return <PlansPage />;
  }
  if (activeRoute === "notes") {
    return <NotesPage />;
  }
  if (activeRoute === "journal") {
    return <JournalPage />;
  }
  if (activeRoute === "history") {
    return <HistoryPage />;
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
