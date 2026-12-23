import { useState } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import {
  AlertBanner,
  Badge,
  Button,
  Card,
  Dialog,
  Drawer,
  EmptyState,
  Field,
  IconButton,
  Input,
  LoadingState,
  Select,
  Textarea,
} from "./index";

describe("M11 Phase 11A — Shared UI Primitives", () => {
  it("renders Button variants and IconButton with accessible label", async () => {
    const user = userEvent.setup();
    const onClick = vi.fn();

    render(
      <div>
        <Button variant="primary" onClick={onClick}>
          Save
        </Button>
        <Button variant="danger" disabled>
          Delete
        </Button>
        <IconButton aria-label="Close panel" onClick={onClick}>
          X
        </IconButton>
      </div>,
    );

    await user.click(screen.getByRole("button", { name: "Save" }));
    await user.click(screen.getByRole("button", { name: "Close panel" }));
    expect(onClick).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("button", { name: "Delete" })).toBeDisabled();
  });

  it("renders FormControls with validation errors and Field labels", () => {
    render(
      <Card>
        <Field label="Title" error="Title is required">
          <Input invalid placeholder="Enter title" />
        </Field>
        <Field label="Notes" hint="Markdown supported">
          <Textarea rows={2} />
        </Field>
        <Field label="Priority">
          <Select defaultValue="medium">
            <option value="medium">Medium</option>
            <option value="high">High</option>
          </Select>
        </Field>
      </Card>,
    );

    expect(screen.getByLabelText("Title")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByText("Title is required")).toBeInTheDocument();
    expect(screen.getByText("Markdown supported")).toBeInTheDocument();
    expect(screen.getByLabelText("Priority")).toHaveValue("medium");
  });

  it("renders Badge, AlertBanner with retry, EmptyState, and LoadingState", async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn();

    render(
      <div>
        <Badge tone="success">Valid</Badge>
        <AlertBanner tone="danger" onRetry={onRetry}>
          Load failed
        </AlertBanner>
        <EmptyState title="No items" description="Nothing here yet" />
        <LoadingState label="Loading workspace…" />
      </div>,
    );

    expect(screen.getByText("Valid")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Load failed");
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(onRetry).toHaveBeenCalledTimes(1);
    expect(screen.getByText("No items")).toBeInTheDocument();
    expect(screen.getByText("Loading workspace…")).toBeInTheDocument();
  });

  it("renders Dialog and closes on Escape key or close button", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();

    render(
      <Dialog open onClose={onClose} titleId="test-dlg" title="Confirm Action">
        <p>Dialog body</p>
      </Dialog>,
    );

    expect(screen.getByRole("dialog").parentElement).toBe(document.body);
    expect(screen.getByRole("dialog")).toHaveClass("morrow-fade-in");
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Close dialog" }));
    expect(onClose).toHaveBeenCalledTimes(2);

    // Backdrop click closes dialog, whereas clicking inside body does not
    await user.click(screen.getByText("Dialog body"));
    expect(onClose).toHaveBeenCalledTimes(2);
    await user.click(screen.getByRole("dialog"));
    expect(onClose).toHaveBeenCalledTimes(3);
  });

  it("renders Drawer with slide-in class and cleans up Escape listener on unmount", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();

    const { unmount } = render(
      <Drawer open onClose={onClose} titleId="test-drw" title="Details">
        <p>Drawer body</p>
      </Drawer>,
    );

    const backdrop = screen.getByRole("dialog");
    expect(backdrop.parentElement).toBe(document.body);
    expect(backdrop).toHaveClass("morrow-fade-in");
    expect(backdrop.firstElementChild).toHaveClass("morrow-drawer-enter");

    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Close drawer" }));
    expect(onClose).toHaveBeenCalledTimes(2);

    await user.click(screen.getByRole("dialog"));
    expect(onClose).toHaveBeenCalledTimes(3);

    unmount();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(3);
  });

  it("restores focus to the triggering element when Dialog closes", async () => {
    const user = userEvent.setup();

    function FocusRestoreHarness() {
      const [open, setOpen] = useState(false);
      return (
        <div>
          <button type="button" onClick={() => setOpen(true)}>
            Open Confirm
          </button>
          <Dialog open={open} onClose={() => setOpen(false)} titleId="fr-dlg" title="Confirm">
            <p>Body</p>
          </Dialog>
        </div>
      );
    }

    render(<FocusRestoreHarness />);
    const trigger = screen.getByRole("button", { name: "Open Confirm" });
    trigger.focus();
    await user.click(trigger);

    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    await user.keyboard("{Escape}");

    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    await waitFor(() => {
      expect(trigger).toHaveFocus();
    });
  });

  it("traps Tab and Shift+Tab inside Dialog and links aria-describedby", async () => {
    const user = userEvent.setup();
    render(
      <Dialog
        open
        onClose={() => {}}
        titleId="trap-dlg"
        title="Trapped Dialog"
        description="Dialog description"
      >
        <button type="button">First Action</button>
        <button type="button">Last Action</button>
      </Dialog>,
    );

    const dialog = screen.getByRole("dialog", { name: "Trapped Dialog" });
    expect(dialog).toHaveAttribute("aria-describedby", "trap-dlg-description");
    expect(screen.getByText("Dialog description")).toBeInTheDocument();

    const closeBtn = screen.getByRole("button", { name: "Close dialog" });
    const lastBtn = screen.getByRole("button", { name: "Last Action" });

    await waitFor(() => {
      expect(closeBtn).toHaveFocus();
    });

    // Shift+Tab from first focusable wraps to last
    await user.tab({ shift: true });
    expect(lastBtn).toHaveFocus();

    // Tab from last focusable wraps back to first
    await user.tab();
    expect(closeBtn).toHaveFocus();
  });

  it("keeps a drawer open when Escape dismisses a dialog opened from it", async () => {
    const user = userEvent.setup();
    const closeDrawer = vi.fn();
    function Harness() {
      const [editing, setEditing] = useState(false);
      return (
        <>
          <Drawer open onClose={closeDrawer} titleId="details" title="Details">
            <button onClick={() => setEditing(true)}>Edit details</button>
          </Drawer>
          {editing && (
            <Dialog open onClose={() => setEditing(false)} titleId="edit" title="Edit">
              <button>Save</button>
            </Dialog>
          )}
        </>
      );
    }
    render(<Harness />);
    const edit = screen.getByRole("button", { name: "Edit details" });
    await user.click(edit);
    await waitFor(() => expect(screen.getByRole("button", { name: "Close dialog" })).toHaveFocus());
    await user.tab();
    expect(screen.getByRole("button", { name: "Save" })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Edit" })).toBeNull();
    expect(closeDrawer).not.toHaveBeenCalled();
    expect(edit).toHaveFocus();
  });

  it("traps Tab inside Drawer and restores focus on close", async () => {
    const user = userEvent.setup();

    function DrawerHarness() {
      const [open, setOpen] = useState(false);
      return (
        <div>
          <button type="button" onClick={() => setOpen(true)}>
            Open Drawer Trigger
          </button>
          <Drawer
            open={open}
            onClose={() => setOpen(false)}
            titleId="trap-drw"
            title="Drawer Title"
            subtitle="Drawer subtitle"
          >
            <button type="button">Drawer Action</button>
          </Drawer>
        </div>
      );
    }

    render(<DrawerHarness />);
    const trigger = screen.getByRole("button", { name: "Open Drawer Trigger" });
    trigger.focus();
    await user.click(trigger);

    const drawer = await screen.findByRole("dialog", { name: "Drawer Title" });
    expect(drawer).toHaveAttribute("aria-describedby", "trap-drw-subtitle");

    const closeBtn = screen.getByRole("button", { name: "Close drawer" });
    const actionBtn = screen.getByRole("button", { name: "Drawer Action" });

    await waitFor(() => {
      expect(closeBtn).toHaveFocus();
    });

    await user.tab();
    expect(actionBtn).toHaveFocus();
    await user.tab();
    expect(closeBtn).toHaveFocus();

    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
    await waitFor(() => {
      expect(trigger).toHaveFocus();
    });
  });
});
