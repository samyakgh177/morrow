# Morrow — macOS Release & Packaging Guide

## 1. Product Metadata

- **Product Name:** `Morrow`
- **Cargo Package:** `morrow` (`morrow_lib`)
- **Version:** `0.1.0`
- **Bundle Identifier:** `com.samyakg.morrow`
- **Author:** `samyak`

## 2. Supported macOS Baseline & Architecture

- **Minimum macOS Version:** `13.0` (macOS Ventura)
  - **Rationale:** Apple Silicon (`arm64`) requires macOS 11.0+, and macOS 13.0 provides a modern WKWebView baseline (modern CSS `color-scheme`, system UI fonts, `Intl.supportedValuesOf("timeZone")`) while remaining compatible with Ventura, Sonoma, Sequoia, and newer releases.
- **Architecture Support:**
  - **Apple Silicon (`aarch64-apple-darwin`):** Native target, built and tested on Apple M3 (`arm64`).
  - **Intel (`x86_64-apple-darwin`):** Not configured or tested; universal binaries are not enabled in this release baseline.

## 3. Security, Hardened Runtime & Entitlements

- **CSP:** Strict `default-src 'self'` policy configured in `src-tauri/tauri.conf.json`.
- **Capabilities (`src-tauri/capabilities/default.json`):** `core:default` and `opener:default` only.
- **Hardened Runtime:** Enabled (`bundle.macOS.hardenedRuntime = true`).
- **Entitlements (`src-tauri/Entitlements.plist`):** Minimal empty `<dict/>` — no broad filesystem, network server/client, device, automation, or JIT entitlements are granted.

### Application Icon Assets & Generation

- **Design:** "Dawn Horizon M" — warm ivory architectural **M** over a rising golden dawn sun on a deep pine-slate macOS squircle (`1024×1024` master).
- **Generated assets (`src-tauri/icons/`):**
  - macOS bundle icon: `src-tauri/icons/icon.icns` (contains `16×16`, `16×16@2x`, `32×32`, `32×32@2x`, `128×128`, `128×128@2x`, `256×256`, `256×256@2x`, `512×512`, `512×512@2x`)
  - PNG / cross-platform assets: `32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico`, and Windows Store logos.
- **Regeneration command:**
  ```bash
  pnpm tauri icon <path-to-1024x1024-master.png>
  ```

## 4. Building Local `.app` and `.dmg` Artifacts

From the repository root:

```bash
pnpm tauri build
```

Or build only the `.app` bundle without creating a `.dmg`:

```bash
pnpm tauri build --bundles app
```

### Artifact Output Paths (Apple Silicon)

- **Application bundle:** `src-tauri/target/release/bundle/macos/Morrow.app`
- **Disk image:** `src-tauri/target/release/bundle/dmg/Morrow_0.1.0_aarch64.dmg`

## 5. Signing & Notarization Prerequisites

Local builds succeed without Apple Developer credentials. Public distribution outside the local machine requires:

1. **Developer ID Application Certificate** installed in the macOS Keychain (or exported `.p12` + `APPLE_SIGNING_IDENTITY` environment variable).
2. **Apple Developer / App Store Connect credentials** (`APPLE_ID`, `APPLE_PASSWORD` app-specific password, `APPLE_TEAM_ID`, or an App Store Connect API key).
3. **Notarization & Stapling:**

```bash
xcrun notarytool submit src-tauri/target/release/bundle/dmg/Morrow_0.1.0_aarch64.dmg \
  --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
xcrun stapler staple src-tauri/target/release/bundle/dmg/Morrow_0.1.0_aarch64.dmg
```

4. **Verification Commands (post-signing):**

```bash
codesign --verify --deep --strict --verbose=2 src-tauri/target/release/bundle/macos/Morrow.app
spctl --assess --type exec --verbose=4 src-tauri/target/release/bundle/macos/Morrow.app
xcrun stapler validate src-tauri/target/release/bundle/dmg/Morrow_0.1.0_aarch64.dmg
```

## 6. Local M10E Packaging & Verification Results

- **Build command:** `pnpm tauri build` (Apple Silicon `aarch64-apple-darwin`, release profile)
- **Artifacts produced & verified:**
  - `src-tauri/target/release/bundle/macos/Morrow.app` (`11.01 MiB` / `11M` on disk; executable `Contents/MacOS/morrow` `11,441,920` bytes, `Mach-O 64-bit executable arm64`; `icon.icns` `98,451` bytes)
  - `src-tauri/target/release/bundle/dmg/Morrow_0.1.0_aarch64.dmg` (`4.68 MiB` / `4.7M` on disk)
- **`Info.plist` verified:** `CFBundleName = "Morrow"`, `CFBundleIdentifier = "com.samyakg.morrow"`, `CFBundleShortVersionString = "0.1.0"`, `LSMinimumSystemVersion = "13.0"`, `NSHighResolutionCapable = true`.
- **Signing status:** Unsigned / ad-hoc linker-signed (`Signature=adhoc`, `TeamIdentifier=not set`). Cannot be distributed publicly without Gatekeeper warnings until signed with a `Developer ID Application` certificate and notarized.
- **GUI cold-start measurement (5 isolated `HOME` launches via `CoreGraphics` `CGWindowListCopyWindowInfo`, process start → WindowServer layer-0 window):**
  - Runs: `895.7 ms`, `262.2 ms`, `267.9 ms`, `210.7 ms`, `224.6 ms`
  - **Median:** `262.2 ms` | **Worst-case:** `895.7 ms` (Target: `< 1,500 ms` — **Pass**)
  - *Limitation:* Measures WindowServer window appearance; final WebKit DOM paint and interactive smoke tests require manual GUI walkthrough.
- **Isolated `app_data_dir` & backup check:** Launching `Morrow.app` with an isolated `HOME` created `Library/Application Support/com.samyakg.morrow/morrow.sqlite` (WAL mode) and `backups/auto-2026-12-10-*.sqlite` without touching the user's workspace database.

## 7. Remaining Manual Checks Before Distribution

- Interactive GUI smoke test of all 14 workflows in the packaged `Morrow.app` (status: `NOT TESTED` interactively in the standalone `.app` GUI; all 14 workflows are verified via automated Rust & Vitest suites).
- Execute [docs/M10_ACCESSIBILITY_CHECKLIST.md](./M10_ACCESSIBILITY_CHECKLIST.md) (keyboard-only walkthrough, VoiceOver, light/dark contrast, reduced motion).
- Sign with `Developer ID Application` + `Entitlements.plist` + Hardened Runtime, notarize via `xcrun notarytool`, and staple before external distribution.
