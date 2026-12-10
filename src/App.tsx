import { lazy, Suspense } from "react";
import { AppShell } from "./app/layout/AppShell";
import { NAV_ITEMS } from "./app/navigation/nav-items";
import { AppProviders } from "./app/providers/AppProviders";
import { LoadingState } from "./components/ui";
import { TodayPage } from "./features/today/TodayPage";
import { useUiStore } from "./stores/ui-store";

const UpcomingPage = lazy(() =>
  import("./features/upcoming/UpcomingPage").then((m) => ({ default: m.UpcomingPage })),
);
const CalendarPage = lazy(() =>
  import("./features/calendar/CalendarPage").then((m) => ({ default: m.CalendarPage })),
);
const RecurringPage = lazy(() =>
  import("./features/recurrence/RecurringPage").then((m) => ({ default: m.RecurringPage })),
);
const HabitsPage = lazy(() =>
  import("./features/habits/HabitsPage").then((m) => ({ default: m.HabitsPage })),
);
const InboxPage = lazy(() =>
  import("./features/inbox/InboxPage").then((m) => ({ default: m.InboxPage })),
);
const NotesPage = lazy(() =>
  import("./features/notes/NotesPage").then((m) => ({ default: m.NotesPage })),
);
const AreasPage = lazy(() =>
  import("./features/organization/AreasPage").then((m) => ({ default: m.AreasPage })),
);
const GoalsPage = lazy(() =>
  import("./features/organization/GoalsPage").then((m) => ({ default: m.GoalsPage })),
);
const ProjectsPage = lazy(() =>
  import("./features/organization/ProjectsPage").then((m) => ({ default: m.ProjectsPage })),
);
const PlansPage = lazy(() =>
  import("./features/plans/PlansPage").then((m) => ({ default: m.PlansPage })),
);
const JournalPage = lazy(() =>
  import("./features/journal/JournalPage").then((m) => ({ default: m.JournalPage })),
);
const HistoryPage = lazy(() =>
  import("./features/history/HistoryPage").then((m) => ({ default: m.HistoryPage })),
);
const SettingsPage = lazy(() =>
  import("./features/settings/SettingsPage").then((m) => ({ default: m.SettingsPage })),
);
const ModulePlaceholder = lazy(() =>
  import("./features/placeholder/ModulePlaceholder").then((m) => ({
    default: m.ModulePlaceholder,
  })),
);

function ActiveScreen() {
  const activeRoute = useUiStore((s) => s.activeRoute);

  if (activeRoute === "today") {
    return <TodayPage />;
  }

  let screen;
  if (activeRoute === "upcoming") {
    screen = <UpcomingPage />;
  } else if (activeRoute === "calendar") {
    screen = <CalendarPage />;
  } else if (activeRoute === "recurring") {
    screen = <RecurringPage />;
  } else if (activeRoute === "habits") {
    screen = <HabitsPage />;
  } else if (activeRoute === "inbox") {
    screen = <InboxPage />;
  } else if (activeRoute === "goals") {
    screen = <GoalsPage />;
  } else if (activeRoute === "projects") {
    screen = <ProjectsPage />;
  } else if (activeRoute === "areas") {
    screen = <AreasPage />;
  } else if (activeRoute === "plans") {
    screen = <PlansPage />;
  } else if (activeRoute === "notes") {
    screen = <NotesPage />;
  } else if (activeRoute === "journal") {
    screen = <JournalPage />;
  } else if (activeRoute === "history") {
    screen = <HistoryPage />;
  } else if (activeRoute === "settings") {
    screen = <SettingsPage />;
  } else {
    const currentItem = NAV_ITEMS.find((item) => item.id === activeRoute) ?? NAV_ITEMS[0];
    screen = <ModulePlaceholder item={currentItem} />;
  }

  return (
    <Suspense fallback={<LoadingState label="Loading view…" />}>
      {screen}
    </Suspense>
  );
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
