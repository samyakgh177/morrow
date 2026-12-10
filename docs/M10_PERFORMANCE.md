# Morrow M10B — Performance Verification Report

## Environment & Methodology

- **Hardware:** Apple M3 (`arm64`), 8 GB RAM
- **OS:** macOS 27.2.1 (Build `26B131`)
- **Backend Build Mode:** Rust `release` profile (`lto = true`, `opt-level = 3`, `codegen-units = 1`, `panic = "abort"`, `strip = true`) via `cargo test --release --manifest-path src-tauri/Cargo.toml --test performance_backend -- --nocapture`
- **Frontend Test Environment:** Vitest 5.1.2 + jsdom 31.0.1 (`src/features/today/TodayPage.perf.test.tsx`)
- **Fixtures:** Isolated temporary directories (`std::env::temp_dir()`); no user workspace data touched.
  - 200 task occurrences across 5 dates (`2026-12-08`..`2026-12-12`), mixed `todo`/`done` and timed/untimed rows, plus 5 daily habits and 60 calendar events across 3 months.
  - 60-day JSON curriculum (`6` phases, `60` days, `180` tasks, `180` resources), including `pre-import-*` SQLite online backup + atomic transaction.
  - 3 recurring series (`daily`, `Mon/Wed/Fri` weekly, `monthly`) evaluated with `recurrence_horizon_days = 365` (`533` occurrences generated).

## Baseline Measurements & Target Status

| Operation | Target | Measured Result (Median / Worst) | Status | Repeatable? |
|---|---|---|---:|---|
| **DB / AppState cold init (fresh DB, 3 runs)** | Part of `< 1.5s` cold start | `8.94 ms` / `15.18 ms` | **Pass** (backend component) | Yes (`performance_backend.rs`) |
| **DB / AppState init (populated DB, 5 runs)** | Part of `< 1.5s` cold start | `0.51 ms` / `0.58 ms` | **Pass** (backend component) | Yes (`performance_backend.rs`) |
| **Full `.app` GUI cold start** | `< 1.5 s` | Not measured in headless CLI | **Unmeasured** (manual/packaging procedure below) | Manual stopwatch / `signpost` |
| **Today backend (200 tasks + rollover + habits, 15 runs)** | `< 100 ms` | `0.35 ms` / `3.02 ms` | **Pass** | Yes (`performance_backend.rs`) |
| **Today frontend jsdom render (200 tasks, 3 runs)** | `< 100 ms` (in native WebKit) | `253.8 ms` / `379.0 ms` (jsdom overhead) | **Unverified in live WebKit** | Yes (jsdom) |
| **60-day plan import (preview + backup + 180 tasks/resources, 5 runs)** | `< 2.0 s` | `36.75 ms` / `45.70 ms` | **Pass** | Yes (`performance_backend.rs`) |
| **1-year recurrence generation (3 series, 533 occurrences)** | No noticeable blocking | `27.71 ms` initial; `8.97 ms` / `9.14 ms` re-eval (5 runs) | **Pass** | Yes (`performance_backend.rs`) |
| **Calendar navigation (12 day/week/month range queries)** | Immediate | `0.15 ms` / `0.38 ms` | **Pass** | Yes (`performance_backend.rs`) |

## Changes Made

1. **`src-tauri/tests/performance_backend.rs`:** Added deterministic release/debug integration benchmark covering DB initialization, 200-task Today queries, 60-day plan import, 1-year recurrence generation (533 occurrences), and 12-window calendar navigation.
2. **`src/features/today/TodayPage.perf.test.tsx`:** Added deterministic 200-task `TodayPage` render benchmark.
3. **`src-tauri/src/lib.rs`:** Gated `use specta_typescript::Typescript;` under `#[cfg(any(debug_assertions, test))]` to eliminate an unused-import compiler warning in `--release` builds.

No backend query or architecture rewrites were needed because all backend targets passed with >30x headroom.

## Manual GUI Cold-Start & WebKit Measurement Procedure (M10E)

1. Build the macOS `.app` bundle (`pnpm tauri build --bundles app`).
2. Ensure no running Morrow instance is open (`killall Morrow || true`).
3. Measure wall-clock time from `open -W -a Morrow.app` launch / `os_signpost` until `Today` renders (`< 1.5s` target).
4. In WebKit Inspector Timeline, record `TodayPage` render with 200 seeded tasks (`< 100ms` target).
