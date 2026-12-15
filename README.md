# Kuma Map

**A live network map for [Uptime Kuma](https://github.com/louislam/uptime-kuma) v2** — drag your monitors onto a canvas, wire them together, and watch the status change in real time. Think *The Dude* network map, but fed by Uptime Kuma.

It runs as a **separate service** next to Uptime Kuma. It only *reads* from Kuma, so your Uptime Kuma installation and its source code stay untouched and can be upgraded freely.

🇮🇩 [Baca dalam Bahasa Indonesia](README.id.md)

![Kuma Map overview](docs/screenshots/overview.png)

## Features

- **Live status** from Uptime Kuma: up / down / pending / maintenance / n/a, with response time on every node.
- **Multiple maps**, each with its own layout and its own background image (e.g. a floor plan). Tabs show how many nodes are down per map.
- **Drag & drop editor**: place monitors from a searchable list, draw links, add free-form label nodes, 12 line icons, snap-to-grid, pan and zoom.
- **Problems stand out**: a down device turns red and blinks, links touching a down device turn red and dashed, and a *DOWN · all maps* panel jumps straight to the node.
- **Click a node** to open that monitor in Uptime Kuma.
- **Login required** for the whole app (pages, API, live stream and images), plus an optional second password for editing.
- **Portable**: one small Docker container, the only state is a `data/` folder. Copy it to move servers.
- Light and dark theme (follows your system), English and Indonesian UI (follows your browser).
- No telemetry, no external requests, no third-party assets — the front end is plain JavaScript + SVG embedded in a single Rust binary.

<table>
  <tr>
    <td><img src="docs/screenshots/overview-dark.png" alt="Dark theme"></td>
    <td><img src="docs/screenshots/branch-map.png" alt="Multiple maps"></td>
  </tr>
  <tr>
    <td align="center">Dark theme (follows your system)</td>
    <td align="center">Several maps, one tab each</td>
  </tr>
</table>

![Edit mode](docs/screenshots/edit-mode.png)

<sub>Screenshots use fictional demo data.</sub>

## How it works

```
┌──────────────┐   /metrics (API key)       ┌─────────────────────┐
│ Uptime Kuma  │ ─────────────────────────► │      Kuma Map       │ ──► browsers
│  (unchanged) │   or Socket.IO (read-only) │  Rust + SQLite      │     (live via SSE)
└──────────────┘                            │  layouts in /data   │
                                            └─────────────────────┘
```

Kuma Map keeps the monitor list and latest status in memory, stores *only the map layouts* (nodes, links, backgrounds) in its own SQLite database, and pushes changes to open browsers with Server-Sent Events.

## Quick start

Requirements: Docker with Docker Compose, and an Uptime Kuma **v2** instance reachable from the container.

### Option 1 — prebuilt image, no clone needed (recommended)

Create an empty folder with a single `docker-compose.yml`:

```yaml
services:
  kuma-map:
    image: ghcr.io/nimdasx/uptime-kuma-ehc:latest   # multi-arch: amd64 + arm64
    container_name: kuma-map
    restart: unless-stopped
    ports:
      - "8080:8080"
    environment:
      KUMA_URL: https://kuma.example.com      # your Uptime Kuma
      KUMA_API_KEY: uk1_xxxxxxxx              # Uptime Kuma → Settings → API Keys
      APP_USERNAME: admin
      APP_PASSWORD: choose-a-long-password    # required (write $$ for a literal $)
    volumes:
      - ./data:/data                          # all state lives here
```

```bash
docker compose up -d
```

Open <http://localhost:8080>, sign in, click **Edit**, and add monitors from the left-hand list (**Add all to this map** places everything at once as a grid).

To update later: `docker compose pull && docker compose up -d`. To stay on a fixed release, use a version tag such as `:0.4.1` instead of `:latest`. Your maps are kept in `./data`.

### Option 2 — build from source

```bash
git clone https://github.com/nimdasx/uptime-kuma-ehc.git
cd uptime-kuma-ehc
cp .env.example .env     # then edit KUMA_URL, KUMA_API_KEY, APP_PASSWORD
docker compose up -d --build
```

> The app refuses to start without `APP_PASSWORD`. If you really want no login (for example it is already behind SSO), set `AUTH_DISABLED=true`. All other settings are listed under [Configuration](#configuration).

## Configuration

All settings are environment variables (put them in `.env`).

| Variable | Default | Description |
|---|---|---|
| `KUMA_URL` | – (required) | Address of Uptime Kuma, as seen from the container. |
| `KUMA_PUBLIC_URL` | `KUMA_URL` | Address used for the “open in Kuma” links in the browser. |
| `KUMA_API_KEY` | – | Uptime Kuma API key. When set, data is read by polling `/metrics`. |
| `KUMA_MODE` | `metrics` | `metrics`, or `socket` to use the Socket.IO API (see below). |
| `POLL_SECONDS` | `10` | Polling interval in `metrics` mode. |
| `KUMA_USERNAME` / `KUMA_PASSWORD` | – | Alternative to an API key: sign in over Socket.IO. Use a dedicated account **without 2FA**. |
| `KUMA_TOTP` | – | One-time code, only if the Kuma account has 2FA (not practical for a long-running service). |
| `APP_USERNAME` | `admin` | Login for Kuma Map itself. |
| `APP_PASSWORD` | – (required) | Password for Kuma Map itself. |
| `AUTH_DISABLED` | `false` | `true` turns the login off. Only do this if access is restricted elsewhere. |
| `EDIT_PASSWORD` | – | Optional extra password for *editing*. Empty = every signed-in user can edit. |
| `PORT` | `8080` | Host port (compose file). |

### Data sources: `/metrics` vs Socket.IO

| | `/metrics` (API key) | Socket.IO (username/password) |
|---|---|---|
| Credentials | API key, no account password stored | Kuma username + password |
| Freshness | up to `POLL_SECONDS` behind | real time |
| Monitor groups, error messages | not available | available |
| Works with Kuma 2.5.x | ✅ | ✅ |

API-key mode is the default because it is the simplest and safest. Uptime Kuma 2.5.x does not accept API keys for Socket.IO; newer versions may (`KUMA_MODE=socket` with `KUMA_API_KEY` sends the key as a Bearer header).

## Using the map

| Action | How |
|---|---|
| Edit | **Edit** button (top right) |
| Add a monitor | Click it in the left-hand list |
| Move a node | Drag it |
| Link two nodes | **Link** tool (`L`), click both nodes; click again to remove the link |
| Rename / change icon | Select a node, use the panel on the right |
| Free-form node | **+ Label** |
| Background image | **Background…** (png, jpeg, webp, gif) |
| New / rename / delete map | **+ map**, **Rename**, **Delete map** |
| Fit to screen | **Fit** (`F`) |
| Delete selection | `Del` |

The UI language follows your browser; add `?lang=en` or `?lang=id` to the URL to override it.

## Security notes

- Every page and API call needs a login; the session is an `HttpOnly`, `SameSite=Strict` cookie. Sessions live in memory, so restarting the container signs everyone out.
- Failed sign-ins are slowed down and, after 10 failures in 5 minutes, locked for a few minutes (this limit is global, not per IP).
- **Use HTTPS** if the app is reachable beyond a trusted network — put it behind a reverse proxy. The cookie gets the `Secure` flag automatically when the proxy sends `X-Forwarded-Proto: https`.
- It is a single shared account; there are no per-user roles besides the optional edit password.
- Give the Kuma API key / account the least access you can. Kuma Map never writes to Uptime Kuma.

## Upgrading, backups and downgrades

**Upgrading** is just pulling the new image (or rebuilding) and restarting. Read the *Migration* notes of each release in [CHANGELOG.md](CHANGELOG.md) first.

- The database carries a schema version (`PRAGMA user_version`). When a new release needs a schema change, it migrates automatically at startup, each step in its own transaction (a failed step is rolled back).
- **Before any migration, a backup is written** to `data/backups/` (`map.db.v<old>-<date>.bak`, plus any files the migration touches). The last 10 are kept. Restore by stopping the container and copying the `.bak` file back over `data/map.db` (delete `map.db-wal` and `map.db-shm` next to it).
- **Downgrades are refused.** If the database was written by a newer release, an older one stops with a clear error instead of damaging your maps. Restore a backup if you really need to go back.
- Pin a version tag (e.g. `:0.5.0`) rather than `:latest` in production, and upgrade deliberately.
- Releases older than 0.5.0 have no downgrade guard; do not run them on a database that a newer release has touched.

**Moving to another server:** everything lives in `./data` (`map.db` plus one background image per map). Stop the container, copy that folder together with your compose file / `.env`, and start it on the new host.

## Development

```bash
docker compose up -d --build        # build and run everything in Docker
```

Or with a local Rust toolchain:

```bash
KUMA_URL=https://kuma.example.com KUMA_API_KEY=... APP_PASSWORD=dev-password \
DATA_DIR=./data LISTEN=127.0.0.1:8080 cargo run
```

In debug builds the files in `web/` are read from disk, so you can edit the front end and just reload the page. Release builds embed them in the binary.

```
src/main.rs     HTTP API, auth, SSE, static files
src/kuma.rs     Socket.IO client for Uptime Kuma
src/metrics.rs  /metrics poller (API-key mode)
src/db.rs       SQLite layer and migrations
web/            front end: index.html, app.js, style.css, login.html
```

See [CHANGELOG.md](CHANGELOG.md) for the history.

## License

[MIT](LICENSE) © 2026 nimdasx

## Disclaimer

Kuma Map is an independent, unofficial project and is **not affiliated with, endorsed by, or part of Uptime Kuma**. “Uptime Kuma” is the name of its respective project.
