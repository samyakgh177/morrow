# Morrow Application Updates & Release Guide

The current build uses manual installation. To enable in-app updates for a future release, configure the public key and set `bundle.createUpdaterArtifacts` to `true` before building.

Morrow uses the official Tauri 2 updater (`tauri-plugin-updater` + `tauri-plugin-process`) with a static update manifest hosted on GitHub Releases.

- **Bundle identifier:** `com.samyakg.morrow`
- **Supported target (initial):** `darwin-aarch64` (macOS Apple Silicon)
- **Update manifest endpoint:** `https://github.com/samyakgh177/morrow/releases/latest/download/latest.json`

---

## 1. Signing Key Security & Setup

Tauri requires an asymmetric Minisign key pair to authenticate update archives:

- **Public key:** Stored in `src-tauri/tauri.conf.json` under `plugins.updater.pubkey`. Safe to commit.
- **Private key:** Must **never** be committed to Git, stored in source code, or placed in frontend environment variables.

> [!CAUTION]
> **Back up your private signing key securely (e.g., password manager + encrypted offline backup).**
> Losing the private key prevents existing Morrow installations from verifying and accepting future in-app updates—users would be forced to manually download and reinstall a new DMG.

Local development with `pnpm tauri dev` can run without the public key. In-app updates become available after you configure the key and restart Morrow. Release builds require the public key.

### Generating a Key Pair

Run the official Tauri CLI command outside the repository:

```bash
mkdir -p ~/.tauri
pnpm tauri signer generate -w ~/.tauri/morrow.key
```

This creates:
- `~/.tauri/morrow.key` (private key, encrypted with your chosen password)
- `~/.tauri/morrow.key.pub` (public key)

Copy the contents of `~/.tauri/morrow.key.pub` into `src-tauri/tauri.conf.json` under `plugins.updater.pubkey`.

### Supplying the Private Key to Release Builds

Never place the private key in the repository. Supply it at build time via environment variables (locally or via encrypted CI secrets):

```bash
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/morrow.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="your-key-password"
```

---

## 2. Apple Signing vs. Tauri Updater Signing

These are distinct, complementary mechanisms:

- **Tauri updater signing (`minisign`):** Authenticates `.app.tar.gz` update archives downloaded by the in-app updater so tampered or unofficial packages are rejected.
- **Apple Developer ID signing:** Cryptographically identifies the macOS `.app` and `.dmg` to macOS Gatekeeper.
- **Apple notarization:** Apple's automated malware check required for smooth Gatekeeper launch on user machines.

Tauri updater signatures do **not** replace Apple Developer ID signing or notarization.

---

## 3. GitHub Release Workflow

Note the difference between the two macOS artifacts:
- **`.dmg`:** First-time manual installer for new users.
- **`.app.tar.gz` + `.sig`:** Signed update archive consumed by the in-app Tauri updater.

### Step-by-Step Release Process

1. **Update the application version** consistently across:
   - `package.json` (`"version"`)
   - `src-tauri/Cargo.toml` (`version`)
   - `src-tauri/tauri.conf.json` (`"version"`)
2. **Write release notes** summarizing changes for the release and `latest.json` `notes`.
3. **Verify updater artifacts are enabled** in `src-tauri/tauri.conf.json`:
   - `"bundle": { "createUpdaterArtifacts": true, ... }`
   - `"plugins": { "updater": { "pubkey": "...", "endpoints": [...] } }`
4. **Supply the private signing key securely** via `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
5. **Build the macOS application and updater artifacts:**
   ```bash
   pnpm tauri build --target aarch64-apple-darwin
   ```
   Expected artifacts under `src-tauri/target/aarch64-apple-darwin/release/bundle/`:
   - `macos/Morrow.app`
   - `macos/Morrow.app.tar.gz`
   - `macos/Morrow.app.tar.gz.sig`
   - `dmg/Morrow_<version>_aarch64.dmg`
6. **Create the static `latest.json` manifest** using the exact signature string from `Morrow.app.tar.gz.sig`:
   ```json
   {
     "version": "0.1.1",
     "notes": "Release notes for 0.1.1",
     "pub_date": "2026-12-15T10:00:00Z",
     "platforms": {
       "darwin-aarch64": {
         "signature": "<CONTENTS_OF_Morrow.app.tar.gz.sig>",
         "url": "https://github.com/samyakgh177/morrow/releases/download/v0.1.1/Morrow.app.tar.gz"
       }
     }
   }
   ```
7. **Publish GitHub Release assets** on tag `v<version>` (e.g., `v0.1.1`):
   - `latest.json`
   - `Morrow.app.tar.gz`
   - `Morrow.app.tar.gz.sig`
   - `Morrow_<version>_aarch64.dmg`
8. **Verify public manifest accessibility:**
   ```bash
   curl -fsSL https://github.com/samyakgh177/morrow/releases/latest/download/latest.json
   ```
9. **Check for updates from an older updater-enabled build** (`0.1.0` built with `pubkey` and `endpoints` configured).
10. **Download, install, restart, and verify** the new version (`0.1.1`) and confirm existing SQLite data, settings, and backups are intact.

---

## 4. First-Upgrade Compatibility & Manual E2E Test (0.1.0 → 0.1.1)

Any `0.1.0` build created **before** `pubkey`, `endpoints`, and updater permissions were configured cannot receive in-app updates.

### End-to-End Verification Procedure

1. Configure `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` and keep version at `0.1.0`.
2. Build and install the updater-enabled `0.1.0` `.dmg` into `/Applications/Morrow.app`.
3. Launch Morrow `0.1.0`, create sample data (tasks, habits, notes, settings), and verify it persists.
4. Bump version to `0.1.1` in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
5. Build `0.1.1` with `TAURI_SIGNING_PRIVATE_KEY` set to generate `Morrow.app.tar.gz` and `Morrow.app.tar.gz.sig`.
6. Publish GitHub Release `v0.1.1` with `latest.json`, `Morrow.app.tar.gz`, `Morrow.app.tar.gz.sig`, and the `0.1.1` `.dmg`.
7. Open the installed `0.1.0` Morrow app → **Settings → Application Updates** → click **Check for Updates**.
8. Verify `v0.1.1` and release notes appear, click **Download Update**, and observe progress.
9. Click **Install and Restart**, confirm the restart dialog, and wait for Morrow to relaunch.
10. Verify **Settings → Application Updates** shows `v0.1.1` and all tasks, habits, notes, settings, and SQLite backups from `0.1.0` remain intact.
