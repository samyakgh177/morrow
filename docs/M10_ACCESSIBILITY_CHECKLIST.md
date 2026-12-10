# Morrow M10C — Manual macOS Accessibility Checklist

Automated Vitest + Testing Library checks verify ARIA roles, focus trapping, Escape dismissal, and focus restoration in jsdom. The following manual checks must be verified in a live macOS Tauri window before final release sign-off:

## 1. Keyboard-Only Navigation
- [ ] Launch Morrow and navigate all primary sidebar views using `Tab` / `Shift+Tab` and `⌘1`–`⌘3`, `⌘,`.
- [ ] Complete/reopen a task, log a habit, create a note, and save a journal entry using only the keyboard.
- [ ] Verify no focus traps exist outside open modals/drawers and all interactive controls show a clear `:focus-visible` ring.

## 2. Command Palette & Dialogs
- [ ] Press `⌘K` to open the Command Palette, filter with typing, move with `↑`/`↓`, execute with `↵`, and close with `Esc` (verifying focus returns to the prior control).
- [ ] Press `⌘N` to open Quick Capture, cycle through all fields with `Tab`/`Shift+Tab`, and verify `Esc` closes and restores focus.
- [ ] Open `PlanImportModal`, `Dialog`, and `Drawer` overlays and verify `Tab` wraps inside the overlay and `Esc` restores focus.

## 3. VoiceOver (macOS Screen Reader)
- [ ] Enable VoiceOver (`⌘F5`) and verify each dialog/drawer announces its accessible title (`aria-labelledby`) and description (`aria-describedby`).
- [ ] Verify the Command Palette announces `"Search commands"` combobox and updates result counts via `aria-live="polite"`.
- [ ] Verify decorative Lucide icons are skipped (`aria-hidden="true"`) and icon-only buttons announce their `aria-label`.

## 4. Light & Dark Theme Focus Visibility & Contrast
- [ ] Switch Settings → Theme between **Light** and **Dark**.
- [ ] Inspect focus rings, disabled states, validation error messages, and semantic badges (`success`, `warning`, `danger`, `info`) in both themes for clear visual contrast.

## 5. Reduced Motion Preference
- [ ] Enable **System Settings → Accessibility → Display → Reduce motion**.
- [ ] Reopen dialogs, drawers, Command Palette, and switch routes; verify transitions are suppressed without hiding content or leaving overlays stuck invisible.
