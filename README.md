# Morrow

A local-first, offline-first personal productivity desktop application for macOS, built with **Tauri 2**, **React**, **TypeScript**, **Rust**, and **SQLite**.

> **Project Status:** Foundation & Specification Phase.  
> Only the starter Tauri 2 + React + TypeScript application and project planning documentation exist today. No product features, extra dependencies, or database migrations have been implemented yet.

---

## Product Vision

Morrow brings daily execution and long-term organization into one calm, fast, dependable macOS desktop workspace—without requiring an internet connection, user account, or cloud service.

Planned core areas:

- **Today & Daily Execution:** Daily focus view, task management, explicit rollover policies, and daily reviews.
- **Recurring Tasks:** Deterministic, timezone-aware schedules with independent occurrence history.
- **Calendar:** Day, week, and month views combining scheduled tasks, standalone events, and habit indicators.
- **Habits:** Boolean, numeric, and duration tracking with frequency-aware streaks.
- **Quick Capture & Inbox:** Frictionless capture with traceable conversion into tasks, projects, goals, notes, or events.
- **Areas, Goals, Milestones & Projects:** Structured long-term organization with derived progress.
- **Structured Learning Plans:** Multi-day, multi-phase learning roadmaps with independent session progression and historical execution snapshots.
- **Focus Timer & Time Tracking:** Restart-safe single global timer and non-overlapping manual time entries.
- **History & Data Safety:** Immutable audit trails, portable JSON export/import, and safe online SQLite backups/restores.

---

## Current Repository Structure

```text
morrow/
├── AGENTS.md                  # Permanent engineering rules & agent instructions
├── README.md                  # This file
├── package.json               # Frontend manifest (React 19, Vite, TypeScript, Tauri CLI)
├── pnpm-lock.yaml
├── tsconfig.json
├── vite.config.ts
├── index.html
├── public/
├── src/                       # Starter React frontend
└── src-tauri/                 # Starter Tauri 2 Rust backend & capabilities
```

*(See [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) for the proposed target layout once implementation begins.)*

---

## Documentation Index

| Document | Purpose |
|---|---|
| [AGENTS.md](./AGENTS.md) | Mandatory rules, architectural boundaries, and workflow instructions for contributors and AI agents |
| [docs/PRODUCT_SPEC.md](./docs/PRODUCT_SPEC.md) | Product modules, user workflows, behavioural constraints, and open product questions |
| [docs/TECHNICAL_SPEC.md](./docs/TECHNICAL_SPEC.md) | Intended technology stack, data conventions, backend/frontend boundary, security, and testing strategy |
| [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) | Layered modular-monolith architecture and proposed directory structure |
| [docs/DATABASE_DESIGN.md](./docs/DATABASE_DESIGN.md) | Initial relational planning model, core invariants, and approval checklist (pre-migration) |
| [docs/DEVELOPMENT_ROADMAP.md](./docs/DEVELOPMENT_ROADMAP.md) | Incremental 10-milestone implementation plan |
| [docs/DECISIONS.md](./docs/DECISIONS.md) | Confirmed architectural/product decisions and unresolved items requiring approval |

---

## Current Baseline Commands

The repository currently contains the untouched Tauri 2 starter app. Once dependencies are installed (`pnpm install`), standard starter commands are:

```bash
# Run frontend dev server
pnpm dev

# Type-check and build frontend
pnpm build

# Run Tauri desktop app in development
pnpm tauri dev
```

*(Note: Rust tests and backend crates have not yet been expanded beyond the starter template.)*
