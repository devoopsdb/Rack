# Rack

Rack is an offline desktop application for managing the stock and distribution of marketing materials — journals, booklets, brochures, posters, flyers, branded gifts, and other countable promotional items. It is a modern replacement for the legacy StockDesk app, built with Tauri 2, Rust, Svelte 5, and TypeScript.

## Features

- **Stock catalog:** current balances, low-stock and out-of-stock status, summary metrics, search, category/status filters, and sorting.
- **Items:** create, edit, and delete items with one category, optional cover image, and initial stock. Item names are unique and balances can never become negative.
- **Images:** JPEG/PNG/WEBP validation, resize to at most 1024px, UUID-named PNG storage, thumbnails, and cleanup on replace/delete.
- **Stock movements:** replenish stock (inflow) and issue single or multiple items (outflow) to a recipient atomically. Over-issuing out-of-stock items is blocked in both UI and backend.
- **Immutable journal:** append-only audit log of receipts and issues with item/category/recipient snapshots, search, type/date/recipient filters, and pagination.
- **Reports:** period selection (all time, today, last 7/30 days, custom), six KPI cards, six Chart.js charts with metric/activity toggles, and full details modals.
- **Dictionaries:** categories and recipients with usage counts, inline rename, duplicate protection, guarded deletion, and show-all search modals.
- **Trilingual UI:** Azerbaijani (default), Russian, and English for both interface and backend error messages.
- **Excel export:** three-sheet Azerbaijani workbook (`Anbar`, `Əməliyyatlar`, `Xülasə`) with formulas and totals.
- **Auto-update:** in-app update banner, download progress, and mandatory database backup before installing an update.
- **Data safety:** WAL SQLite, schema versioning, pre-migration and on-demand `VACUUM INTO` backups with retention of the last five.

## Tech Stack

Pinned versions are defined in `package.json` and `src-tauri/Cargo.toml`:

- **Backend:** Rust 1.100.1, Tauri 2.13.1 (`tauri-build` 2.8.1), plugins dialog 2.9.0 / updater 2.14.1 / process 2.4.0, `serde` 1.0.230, `serde_json` 1.0.157, `thiserror` 2.0.21, `rusqlite` 0.44.0 (bundled), `chrono` 0.4.46, `rust_xlsxwriter` 0.106.0, `image` 0.25.10, `uuid` 1.29.3. Dev: `zip` 9.9.0, `quick-xml` 0.42.0.
- **Frontend:** Svelte 5.61.1 (runes only), TypeScript 6.0.3, Vite 8.4.4, `@sveltejs/vite-plugin-svelte` 7.3.3, `svelte-check` 4.8.1, `@tauri-apps/api` 2.13.0, `@tauri-apps/cli` 2.13.1, plugin bindings dialog 2.9.0 / process 2.4.0 / updater 2.14.1, Chart.js 4.6.3, `@fontsource/inter` 5.3.2, Vitest 5.1.2, `@testing-library/svelte` 5.4.2, jsdom 31.3.0.
- **Tooling:** Node.js 24+ (Vite 8 / Vitest 5 require at least 22.12), pnpm 12.

## Requirements

- Node.js 24 or newer.
- pnpm 12 (`corepack enable` or install pnpm 12).
- Rust 1.100.1 or newer (`rustup` with stable toolchain).
- Platform build prerequisites:
  - **Windows:** WebView2 runtime (already present on current Windows 10/11) and MSVC build tools.
  - **macOS:** Xcode Command Line Tools.
  - **Linux (Ubuntu/Debian):**
    ```bash
    sudo apt-get install libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libgtk-3-dev
    ```

## Commands

```bash
pnpm install                # install frontend dependencies
pnpm tauri dev              # run the desktop app in development
pnpm tauri build            # build desktop bundles
pnpm test                   # run frontend Vitest tests
pnpm check                  # svelte-check / TypeScript checks
pnpm build                  # production frontend build
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Data Storage

The application identifier is `com.rack.stock`.

| Platform | Data location |
| --- | --- |
| Windows | `%APPDATA%\com.rack.stock\` → `rack.db`, `images\`, backups; `%APPDATA%\com.rack.stock\settings.json` (config dir matches app data on Windows) |
| macOS | `~/Library/Application Support/com.rack.stock/` (data: `rack.db`, `images/`, backups) and `~/.config/com.rack.stock/` (config: `settings.json`) |
| Linux | `~/.local/share/com.rack.stock/` (data: `rack.db`, `images/`, backups) and `~/.config/com.rack.stock/` (config: `settings.json`) |

SQLite runs in WAL mode, so `rack.db-wal` and `rack.db-shm` sidecar files are part of the live database. Never delete them individually while the app might still be running; close the app first.

Backups are created with `VACUUM INTO` and stored in the data directory as `rack.backup-YYYY-MM-DD_HH-MM-SS.db` (with a numeric suffix on collision). Only the latest five backups are kept. A backup is always created before schema migrations and before installing an application update.

### Restore from a backup

1. Close Rack completely.
2. Copy the chosen `rack.backup-*.db` file to a safe temporary location.
3. Delete the current `rack.db`, `rack.db-wal`, and `rack.db-shm` files in the data directory (if any exist).
4. Rename the backup copy to `rack.db` and place it in the data directory.
5. Reopen Rack. A fresh WAL is created automatically.

Do not delete `-wal`/`-shm` while Rack is running, and do not overwrite `rack.db` while its sidecar files still belong to the old database.

## Schema Migrations

The database uses `PRAGMA user_version` with `SCHEMA_VERSION` and `MIGRATIONS` in `src-tauri/src/db.rs`.

To add a migration:

1. Bump `SCHEMA_VERSION` by one (for example from `1` to `2`).
2. Append a step `(2, "CREATE TABLE ...;")` to `MIGRATIONS`; each step's version must increment the previous version by exactly one.
3. On open, older databases are checked with `PRAGMA quick_check`, backed up via `VACUUM INTO`, and migrated inside a single `BEGIN IMMEDIATE` transaction. Any error or gap rolls back all changes and leaves `user_version` unchanged.
4. A database with a version newer than `SCHEMA_VERSION` is refused without modification (`schema_from_future`).
5. Add a Rust test covering the new migration, backup creation, rollback behavior, and normalization recomputation, then run:
   ```bash
   cargo test --manifest-path src-tauri/Cargo.toml
   cargo fmt --manifest-path src-tauri/Cargo.toml --check
   cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
   ```

Normalization keys (`name_norm`) are recomputed idempotently after opening the database.

## Release Workflow

`.github/workflows/release.yml` runs on pushes to `main` and via `workflow_dispatch` with an optional `version` input (`x.y.z`; empty means next minor from the latest `v*` tag).

Pipeline stages:

1. **Tests and checks** (`ubuntu-22.04`): validates `TAURI_SIGNING_PRIVATE_KEY` format, runs `pnpm install --frozen-lockfile`, `pnpm test`, `pnpm check`, `cargo test`, `cargo fmt --check`, and `cargo clippy -D warnings`.
2. **Version and draft release:** rejects updater placeholders in `src-tauri/tauri.conf.json`, computes the release version, updates `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/Cargo.lock` using `.github/scripts/set-version.sh`, commits `chore(release): vX.Y.Z [skip ci]`, and creates or reuses a draft GitHub release.
3. **Serial platform builds:** `windows-latest`, `ubuntu-22.04`, and `macos-latest` build with `tauri-apps/tauri-action` and upload installers plus updater metadata (`latest.json`) to the draft release.
4. **Publish:** verifies the draft contains `latest.json`, a Windows installer (`.msi` or `.exe`), a Linux package (`.deb` or `.AppImage`), and a macOS `.dmg`, then publishes the release.

### Updater keys and configuration

1. Generate a signing key pair:
   ```bash
   pnpm tauri signer generate -w <key path> --ci
   ```
2. Add these repository secrets:
   - `TAURI_SIGNING_PRIVATE_KEY` — the private key content (not a file path; at least 200 characters; starts with `dW50cnVzdGVk` or includes `untrusted comment:`).
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — the key password.
3. Replace the placeholders in `src-tauri/tauri.conf.json`:
   - `REPLACE_WITH_PUBLIC_KEY` → your generated public key.
   - `<OWNER>/<REPO>` inside `plugins.updater.endpoints` → your GitHub owner and repository.
4. The CI version job rejects those placeholders until they are replaced.
5. Key rotation: generate a new key pair, put the new public key in `tauri.conf.json`, update both repository secrets, and publish a new release signed with the new key. Older installed versions verify updates using the public key embedded in their current build, so plan rotation around a release signed with the old key that introduces the new key.

Unsigned Windows and macOS builds may show SmartScreen or Gatekeeper warnings. Code signing certificates are not provided by this repository.

## Project Structure

```text
Rack/
├─ src/                          # Svelte 5 + TypeScript frontend
│  ├─ App.svelte                 # app shell, navigation, toast, export, updater
│  ├─ main.ts                    # settings boot before mount
│  ├─ app.css                    # Editorial Shelf design tokens and primitives
│  └─ lib/
│     ├─ api/                    # typed IPC wrappers and DTO types
│     ├─ components/             # reusable accessible components and modals
│     ├─ views/                  # Stock, Journal, Reports, Dictionaries views
│     ├─ i18n/                   # az/ru/en dictionaries and reactive locale
│     ├─ chart.ts                # Chart.js builders and palette
│     ├─ dates.ts, sort.ts       # local date/time and AZ collation helpers
│     └─ version.ts              # app version from package.json
├─ src-tauri/                    # Rust backend and Tauri configuration
│  ├─ src/
│  │  ├─ commands.rs             # thin async Tauri commands
│  │  ├─ db.rs                   # SQLite schema, migrations, backups, state
│  │  ├─ models.rs               # DTOs and AppError
│  │  ├─ i18n.rs, text.rs        # messages, normalization, AZ collation
│  │  ├─ dictionaries.rs         # category/recipient logic
│  │  ├─ queries.rs              # items, stock movements, journal
│  │  ├─ images.rs               # image validation/resizing/preview
│  │  ├─ report.rs               # KPI and chart aggregation
│  │  ├─ export.rs               # Excel workbook builder
│  │  └─ settings.rs             # atomic settings.json handling
│  ├─ capabilities/default.json  # minimal Tauri permissions
│  ├─ icons/                     # generated Rack brand icons
│  └─ tauri.conf.json
├─ .github/                      # release workflow and version scripts
├─ openspec/                     # change specifications and planning artifacts
└─ PROMPT_SPEC.md                # product build specification
```

No license file is included; licensing is left to the repository owner.
