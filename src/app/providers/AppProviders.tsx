import { useEffect, useState, type ReactNode } from "react";
import { QueryClient, QueryClientProvider, useQuery } from "@tanstack/react-query";
import { useAppRolloverLifecycle } from "../../features/rollover/useRolloverLifecycle";
import config from "../../../src-tauri/tauri.conf.json";
import { useUpdaterStore } from "../../features/updates/updater-store";
import { commands, events, type Theme } from "../../lib/bindings";
import { queryKeys, queryRootsForDomain } from "../../lib/query-keys";

function resolveAppliedTheme(theme: Theme): "light" | "dark" {
  if (theme === "dark" || theme === "light") {
    return theme;
  }
  if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return "light";
}

function ThemeAndEventBridge() {
  const { data: settings } = useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.getSettings(),
  });

  useEffect(() => {
    const theme = settings?.theme ?? "system";
    const apply = () => {
      const resolved = resolveAppliedTheme(theme);
      document.documentElement.classList.toggle("dark", resolved === "dark");
    };

    apply();

    if (theme === "system" && typeof window !== "undefined" && typeof window.matchMedia === "function") {
      const media = window.matchMedia("(prefers-color-scheme: dark)");
      media.addEventListener("change", apply);
      return () => media.removeEventListener("change", apply);
    }
    return undefined;
  }, [settings?.theme]);

  return null;
}

function DataChangedSubscriber({ client }: { client: QueryClient }) {
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    events.dataChanged
      .listen((event) => {
        for (const domain of event.payload.domains) {
          for (const key of queryRootsForDomain(domain)) {
            void client.invalidateQueries({ queryKey: [...key] });
          }
        }
      })
      .then((fn) => {
        if (active) {
          unlisten = fn;
        } else {
          fn();
        }
      })
      .catch(() => {
        // Non-Tauri browser/test runtimes without IPC listener support ignore gracefully.
      });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [client]);

  return null;
}

function RolloverLifecycleBridge() {
  useAppRolloverLifecycle();
  return null;
}

function UpdaterLifecycleBridge() {
  const initializeInstalledVersion = useUpdaterStore((s) => s.initializeInstalledVersion);
  const runStartupUpdateCheck = useUpdaterStore((s) => s.runStartupUpdateCheck);

  useEffect(() => {
    void initializeInstalledVersion();
    const timer = window.setTimeout(() => {
      void runStartupUpdateCheck();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [initializeInstalledVersion, runStartupUpdateCheck]);

  return null;
}

export function AppProviders({
  children,
  queryClient,
  enableRolloverLifecycle = true,
  enableUpdaterLifecycle = config.bundle.createUpdaterArtifacts,
}: {
  children: ReactNode;
  queryClient?: QueryClient;
  enableRolloverLifecycle?: boolean;
  enableUpdaterLifecycle?: boolean;
}) {
  const [internalClient] = useState(
    () =>
      queryClient ??
      new QueryClient({
        defaultOptions: {
          queries: {
            retry: false,
            staleTime: 30_000,
          },
        },
      }),
  );

  return (
    <QueryClientProvider client={internalClient}>
      <DataChangedSubscriber client={internalClient} />
      <ThemeAndEventBridge />
      {enableRolloverLifecycle && <RolloverLifecycleBridge />}
      {enableUpdaterLifecycle && <UpdaterLifecycleBridge />}
      {children}
    </QueryClientProvider>
  );
}
