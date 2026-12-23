import { ArrowUpCircle, X } from "lucide-react";
import { Button, IconButton } from "../../components/ui";
import { useUiStore } from "../../stores/ui-store";
import { useUpdaterStore } from "./updater-store";

export function UpdateAvailableBanner() {
  const activeRoute = useUiStore((s) => s.activeRoute);
  const setActiveRoute = useUiStore((s) => s.setActiveRoute);
  const status = useUpdaterStore((s) => s.status);
  const availableVersion = useUpdaterStore((s) => s.availableVersion);
  const bannerDismissed = useUpdaterStore((s) => s.bannerDismissed);
  const dismissBanner = useUpdaterStore((s) => s.dismissBanner);

  const shouldShow =
    (status === "update_available" || status === "ready_to_install") &&
    !bannerDismissed &&
    activeRoute !== "settings";

  if (!shouldShow || !availableVersion) {
    return null;
  }

  const label =
    status === "ready_to_install"
      ? `Morrow v${availableVersion} is ready to install.`
      : `Morrow v${availableVersion} is available.`;

  return (
    <div
      role="status"
      className="flex items-center justify-between gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-4 py-2 text-xs text-[var(--text-primary)]"
    >
      <div className="flex items-center gap-2">
        <ArrowUpCircle className="h-4 w-4 shrink-0 text-[var(--accent)]" />
        <span className="font-medium">{label}</span>
      </div>
      <div className="flex items-center gap-1.5">
        <Button size="sm" variant="secondary" onClick={() => setActiveRoute("settings")}>
          Review in Settings
        </Button>
        <IconButton size="sm" aria-label="Dismiss update notification" onClick={dismissBanner}>
          <X className="h-3.5 w-3.5" />
        </IconButton>
      </div>
    </div>
  );
}
