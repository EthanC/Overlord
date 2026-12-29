# AGENTS.md

How Overlord is built and how to extend it. Read this before you change code. The usual work
is adding a **data source** or a **widget type**, and both have recipes below.

## What Overlord is

Overlord is a grid dashboard of widgets. The main widget is the **feed**: a vertical column of
items that fills in real time from a **data source**. Users add, remove, drag and resize
widgets on desktop. On phones the widgets become a swipeable deck, one widget per screen.

Today there is one user, one dashboard and no authentication. The schema, API and code keep
seams for several users, several dashboards and auth (see [Seams](#seams-for-users-dashboards-and-auth)).
Don't remove those seams.

## Architecture

```
            ┌──────────── server (Rust, axum) ────────────────────────────┐
 external   │ Supervisor ── one task per active feed ── Source::run()     │
 APIs  ◀────┤                                   │ ctx.emit(items)         │
            │                                   ▼                         │
            │         Postgres feed_items (upsert, dedup, retention)      │
            │                                   │ new/changed rows        │
            │                                   ▼                         │
            │  Hub (broadcast channel + last status per feed; dashboards) │
            │          │ WS /api/v1/ws                │ REST /api/v1/...  │
            └──────────┼──────────────────────────────┼───────────────────┘
                       ▼                              ▼
            ┌──────────── web (SvelteKit, rendered on the server) ────────┐
            │ realtime client ─▶ FeedStore (per feed, ref-counted) ◀─ api │
            │                         │                                   │
            │  DashboardStore ─▶ Grid / MobileDeck ─▶ WidgetHost          │
            │                         ─▶ widget component (e.g. feed)     │
            │                         ─▶ source item renderer             │
            └─────────────────────────────────────────────────────────────┘
```

Key ideas:

- **A feed is a configured source instance** (`feeds` table: `source` + normalized `config`).
  Widgets point at a feed. Widgets with the same source and the same normalized config share
  one feed, which means one upstream poller and one stored history. A source whose
  `Source::shared` returns `false` (the demo) instead gives every widget its own feed
  (`feeds.shared = false`, exempt from the unique index); re-saving a widget's unchanged
  source and config keeps its feed. When no widget references a feed any more, it is deleted
  along with its items, and its task stops.
- **A source produces a feed or a list** (`SourceMeta.output`). A `feed` source emits items
  that pile up, newest first, shown by Feed widgets. A `list` source pushes a whole list in its
  own order (a ranking of trends, say) with `ctx.set_list`; each push replaces the one before,
  stored in `feed_lists` (one row per feed) and pushed to clients as a `list` message. List
  widgets show it. See [List sources](#list-sources).
- **Sources run on the server, not in the browser.** The `Supervisor` keeps a task for every
  feed that has a widget, started at boot and when widgets are created or changed. The task
  runs `Source::run` only while the feed is **watched**: while some WebSocket connection is
  subscribed to it (`Hub::subscribe` returns a `FeedSubscription`, which counts as a watcher
  until it is dropped; a tab in the background counts too). So nothing is asked of a source at
  boot or when a widget is saved, until a client subscribes. A minute after a feed's last
  watcher left (`IDLE_AFTER` in `sources/supervisor.rs`; a page loaded again or a connection
  lost for a moment is back sooner), its `run` is dropped where it waits and the feed is
  `idle`. The next watcher starts it again at once, so a polling source polls as the client
  arrives. What it emits first then is what the feed missed, not arrivals: subscribers get
  `resync` in place of the items and load the feed again. A source that fails is started again
  with exponential backoff (2s doubling to 5 min, ±20% jitter) for as long as the feed is
  watched; the backoff resets after 2 min of healthy running, and when the source is started
  for a watcher.
- **Items are persisted.** `ctx.emit` upserts by `(feed_id, external_id)`. Only rows that
  were inserted or actually changed are broadcast. Each feed keeps at most
  `OVERLORD_FEED_RETENTION` items (default 500); it is pruned only after an emit that
  inserted an item, since updates alone cannot make it grow. A stored payload reaches clients
  (a page of items, a pushed item) as the JSON text the database holds (`FeedItem.payload`
  is a `models::RawJson`): the server never parses it on the way out. Call `to_value()` on
  one only where the server itself must look inside.
- **Stopping is bounded.** Told to stop, the server gives open requests 5 s (`DRAIN` in
  `main.rs`; WebSockets are closed at once), then stops the feeds and closes the database.
  A feed's source is dropped where it waits (then, and whenever its feed is left unwatched),
  so whatever it waits on must stop when dropped: `PyRuntime::call` cancels its coroutine (see
  [X sources](#x-sources)).
- **Pages are rendered on the server.** The web app is a SvelteKit app built with
  `adapter-node`. The Rust server serves its files and runs its page renderer (`node
  index.js`) as a child process, passing every other request on to it (`server/src/web/`; see
  [Server rendering](#server-rendering)). The page's `load` reads the dashboard, its widgets and
  sources, and the newest items (or list) of every feed shown from the API, so the first paint
  is complete; the browser then hydrates the page and goes live.
- **Live updates follow "subscribe, then fetch".** The client subscribes over WebSocket. When
  the server answers `subscribed`, the client loads the newest page over REST and merges
  pushed `items` into it by `id`. On reconnect or `resync` it reloads the head. No event is
  lost between the fetch (or the server's rendering of the page) and the subscription.
- **Open dashboards stay in step.** Each tab subscribes to its dashboard over the same
  WebSocket (`subscribe_dashboard`). Every saved change to the dashboard or its widgets
  (`PATCH /dashboards`, widget create, update and delete, `PUT /layout`) sends
  `dashboard_changed` to the dashboard's subscribers once committed (`Hub::dashboard_changed`,
  called by `DashboardWrite::commit`), and every other tab reloads `GET /dashboards/{id}`. Requests carry
  the tab's id in `X-Overlord-Client` (`CLIENT_ID` in `api/client.ts`; the `ClientId`
  extractor reads it), which comes back as the message's `origin`, so the tab that saved
  skips its own changes. See [Front-end behaviour](#front-end-behaviour-worth-knowing),
  "Other tabs". A handler that changes a dashboard or a widget does it through a
  `DashboardWrite` (`api/write.rs`): the transaction, with what its commit owes the rest of
  the server. Its statements run on `write.conn()`; a widget's feed comes from `write.feed`
  (or `write.feed_for_widget`, which keeps the feed a widget already has for the same source
  and config) and one it gives up goes to `write.release`; `write.commit(dashboard_id)`
  commits, starts the tasks of the feeds taken, stops those of the feeds left without a
  widget (deleted in the transaction) and sends `dashboard_changed`. `write.cancel()` ends a
  change that changed nothing, telling nobody. A handler that adds a way to change a
  dashboard or widget uses one too, so none of that can be left out.
- **Types are generated from Rust.** Every API, WS and payload type derives `ts_rs::TS` and is
  exported to `web/src/lib/api/bindings/`. These generated files are committed. Never edit
  them by hand.
- **The server embeds Python.** The X sources ask X through
  [twscrape](https://github.com/vladkens/twscrape), a Python library, which runs inside the
  server process (PyO3, `src/python.rs`); see [X sources](#x-sources). The interpreter starts
  with the first X request, but the binary always links libpython, so building, testing and
  starting the server need Python ([setup](#python)).

## Repository map

```
Dockerfile, compose.yaml     production image (alpine + Python + Node, non-root, read-only) and stack
compose.dev.yaml             Postgres only, for local development
server/                      Rust crate `overlord` (lib + bin)
  migrations/                sqlx migrations, embedded in the binary, applied at startup
  python/                    requirements.in (what the embedded Python needs: twscrape) and the
                             hash-pinned requirements.txt compiled from it
  src/main.rs                env, logging, TLS provider, migrate, serve, graceful shutdown
  src/lib.rs                 `app(state)`: router = /api/v1 + web app + host guard + compression/tracing
  src/config.rs              environment variables (incl. the allowed-host list)
  src/state.rs               AppState (db, hub, sources, supervisor, default user, renderer)
  src/auth.rs                CurrentUser extractor (the auth seam)
  src/error.rs               AppError -> {"error":{"code","message"}}
  src/models.rs              API models (Dashboard, Widget, Feed, FeedItem, GridLayout, ...)
  src/python.rs              PyRuntime: the embedded CPython and its asyncio loop thread
  src/db/                    queries, one module per table group
  src/api/                   REST handlers + WebSocket (ws.rs); write.rs: DashboardWrite, how a
                             handler changes a dashboard or its widgets; media.rs: where media
                             a source resolves on demand plays from now; stocks.rs: what the
                             asset of a stock card trades at now; profiles.rs: who the person
                             of a profile preview is; posts.rs: the post a reply is to
  src/realtime/              Hub and the WS protocol
  src/sources/               Source trait, registry, config schema, supervisor, kit types
                             (rich text, media, translation.rs: a text's translation,
                             list.rs: list items), resolve.rs (media
                             a source resolves when it is played), stock.rs (a traded asset an
                             item names, and who tells its price), profile.rs (the profile of a
                             person an item names, and who tells it), parent.rs (the post an item
                             replies to, and who tells it), kept.rs (upstream's answers to what
                             cards ask, kept for a while), sources
  src/sources/x/             the X sources: XApi, TwscrapeApi + bridge.py, x_search, x_home, x_trends,
                             XPost, timeline.rs (how a feed of posts is polled), pace.rs (how
                             often a feed on auto is), stream.rs (where a broadcast plays from),
                             image.rs (the size a picture is asked of X at: the original),
                             stock.rs (the asset a cashtag names, and what X says it trades at),
                             profile.rs (an account as a profile preview shows it), parent.rs (a
                             post as a parent post preview shows it), hashflags.rs (the pictures X
                             shows after some hashtags, and the animations it gives some likes)
  src/sources/github/        the GitHub source: client.rs (GitHub: the requests, and why one was
                             refused), activity.rs (`github_activity`), people.rs (what the
                             followed people do), events.rs (releases, issues and pull
                             requests from them and the followed organizations), details.rs (what a repository or a pull request is),
                             profile.rs (an account as a profile preview shows it)
  src/web/                   the web app: its files, and pages passed on to the page renderer
                             (renderer.rs: runs `node index.js`, restarts it, proxies to it)
  tests/                     integration tests (need Postgres; see Commands)
web/                         SvelteKit app (adapter-node), rendered on the server
  src/service-worker/        the service worker (desktop notifications and their clicks; no
                             caching), with a tsconfig of its own (WebWorker types)
  src/app.css                shadcn-svelte theme (CSS variables), Tailwind theme, the `type-*` styles,
                             gridstack styles
  src/env.ts                 environment variables (`OVERLORD_API_URL`), read via `$app/env/private`
  src/hooks.server.ts        `handleFetch`: the server's `/api` requests go to the Rust server
  src/routes/+page.server.ts the page's `load`: the dashboard snapshot, sidebar cookie, phone guess
  src/routes/+page.svelte    the dashboard page
  src/lib/api/               REST client, WS client, bindings/ (generated), types.ts
  src/lib/dashboard/         DashboardStore (widgets, optimistic edits, layout saving), snapshot.ts
                             (what a page is rendered with), view.ts (the window it is rendered for)
  src/lib/feeds/             FeedStore (items/status/paging per feed) + merge helpers, ListStore
                             (a list source's list), LiveStore (what both are: the shared
                             subscription, the status, "subscribe, then fetch")
  src/lib/notifications/     the feed widget's announcements of new items: modes, the notifier
                             (chime or desktop notification), the chime, notification text
  src/lib/grid/              Grid (gridstack, desktop), MobileDeck (phones), layout helpers,
                             screen.ts (the grid's rows and the columns a screen shows)
  src/lib/widgets/           widget registry, WidgetFrame/WidgetHost, LiveLight and status (the
                             frame's light and how a widget's body reports its feed's state),
                             tally (a frame lit by an arrival),
                             Report (a widget's empty and failing states), LiveBody (those states
                             for a widget showing a feed's data), widget types (<kind>/)
  src/lib/sources/           source renderer registry, GenericItem, options.ts (a source's
                             switches for each widget), kit/, sources (<id>/)
  src/lib/components/        dialogs, ConfigForm, EditableText, SimpleTooltip/SimpleSelect/Field/
                             ChoiceCards;
                             ui/ = shadcn-svelte components (components.json)
  src/lib/utils.ts           `cn()` and the prop helper types the shadcn components use
  src/lib/brand/             the logo, drawn inline from `brand/identity/logo/`: Mark, Lockup
                             (mark, hairline and wordmark), Wordmark
  src/lib/sidebar/           Sidebar (shadcn Sidebar), the dashboard settings panel, its widths
                             and the saved expanded state
  src/lib/emoji/             Twemoji: `emojiParts` (text -> text and emoji runs), `EmojiText` and
                             `EmojiTooltip` (an emoji's name, from the generated `names.json`)
  scripts/emoji-names.js     writes `names.json`; run it when `@twemoji/api` is updated
  src/lib/hooks/             shadcn-svelte hooks (`is-mobile`, used by the sidebar)
  src/lib/toasts.ts          `toasts.info/success/error`, shown by Sonner (`ui/sonner`)
```

## Commands

Development needs Rust stable, Node ≥ 24, pnpm 12, Docker and Python ≥ 3.10 (see
[Python](#python)).

```sh
cp .env.example .env                          # once; uncomment DATABASE_URL and OVERLORD_PYTHON_PATH
docker compose -f compose.dev.yaml up -d      # Postgres on 127.0.0.1:5432
cd server && cargo run                        # API on 127.0.0.1:8080 (reads ../.env)
cd web && pnpm install && pnpm dev            # UI on :5173: renders pages, proxies /api (incl. WS) to :8080
```

Checks. All of them must pass before work is done:

```sh
# server/  (tests need the dev Postgres; DATABASE_URL comes from .env)
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                                    # also regenerates web/src/lib/api/bindings

# web/
pnpm verify                                   # check (svelte-check) + lint (oxlint) + fmt:check (oxfmt) + test (vitest) + build
pnpm fmt                                      # apply formatting
```

Every integration test runs in its own throwaway database, created by `#[sqlx::test]`. On
Windows, stop a running `cargo run` before `cargo test`, because the running exe is locked.

Docker: `compose.yaml` is the production sample (`docker compose up -d`). It runs the published
image and builds nothing; `docker build .` builds one. Its `env_file` passes all of `.env` to
both containers, so the development section of `.env.example` (`DATABASE_URL`, `OVERLORD_PYTHON_PATH`,
...) must stay commented out there: a development `.env` does not work with it. The
database is created from the `POSTGRES_*` variables, which the `PG*` ones Overlord connects with
refer to, and keeps its data in `./data/postgres`. The image has the server binary (musl, dynamically
linked: a static binary could not load Python's C extensions), Alpine's Python, twscrape and
its dependencies (`/app/python`, installed by hash from `server/python/requirements.txt`),
Alpine's Node.js and the built web app (`/app/web`: `adapter-node`'s output, which bundles
every dependency, so it needs no `node_modules`). The `server`, `python` and runtime stages share one pinned Alpine release
(`ARG ALPINE`), because the binary links that release's libpython; bump them together. It runs
as `1000:1000` and works with any `user:`. Its root is read-only; the only thing
written is twscrape's account file in `/tmp`, a tmpfs in both compose files (without a
writable `/tmp` the X sources report an error and the rest works).

### Environment variables

README.md lists the variables someone running Overlord sets (`.env` beside `compose.yaml`).
The server reads these too; the image sets the first three, and development sets them in
`.env` (see `.env.example`):

| Variable | Purpose |
|---|---|
| `OVERLORD_LISTEN` | Address to listen on. Default `127.0.0.1:8080`; `0.0.0.0:8080` in the image. |
| `OVERLORD_WEB_DIR` | The built web app (`web/build`), see [Server rendering](#server-rendering). Without it the server serves only the API. |
| `OVERLORD_PYTHON_PATH` | Where the embedded Python finds twscrape, see [Python](#python). |
| `OVERLORD_NODE` | The Node.js executable that runs the page renderer. Default `node` on `PATH`. |
| `DATABASE_URL` | The database, as a URL (special characters in the password percent-encoded). Unset, the server connects with the libpq variables `PGHOST`, `PGPORT`, `PGUSER`, `PGPASSWORD` and `PGDATABASE`, as compose does. |
| `OVERLORD_DB_MAX_CONNECTIONS` | Size of the database connection pool. Default 10. |

### Python

The server links CPython through PyO3's stable ABI (`abi3-py310`: any Python from 3.10), so
every `cargo build`, `cargo test`, `cargo clippy` and `cargo run` needs a Python installed,
and the X sources need twscrape installed for it. Once per machine, in `server/`:

```sh
uv venv .venv --python 3.14                              # or: python -m venv .venv
uv pip install -p .venv -r python/requirements.txt       # or: .venv/bin/pip install -r ...
```

Then point the server at the packages in `.env` (the path is relative to `server/`):
`OVERLORD_PYTHON_PATH=.venv/Lib/site-packages` on Windows,
`.venv/lib/python3.14/site-packages` elsewhere. Use the same Python version for the venv and
for the interpreter the server loads: some of the packages are built for one version.

- **Windows.** `python3.dll` must be on `PATH` when the server or a test binary starts, or it
  exits at once with `STATUS_DLL_NOT_FOUND` (0xc0000135). Add the folder of the Python you
  built against to your user `PATH`; for a uv-managed one that is
  `%APPDATA%\uv\python\cpython-3.14-windows-x86_64-none`.
- **Linux and macOS.** Python's shared library and headers are needed (`python3-dev` or
  `python3-devel`); a Python that is not on the linker's path needs `LD_LIBRARY_PATH` (or
  `DYLD_LIBRARY_PATH`) at run time. `PYO3_PYTHON` picks the interpreter to build against.

Environment variables:

| Variable | Purpose |
|---|---|
| `OVERLORD_PYTHON_PATH` | Folders of Python packages, separated like `PATH`; each is added with `site.addsitedir`. Not `PYTHONPATH`: on Windows CPython does not see variables that dotenvy sets after the process starts. |
| `X_COOKIES` | The X session the X sources read with: `"auth_token=...; ct0=..."` (README.md says where to find them). A secret: it is a `config::Secret`, whose `Debug` output hides it; never log it or put it in an error. Without it the X sources report an error. |
| `GITHUB_TOKEN` | The access token of the account the [GitHub source](#github-source) reads for. A secret like `X_COOKIES`. Without it that source reports an error. |

Unit tests need Python but neither twscrape nor `X_COOKIES`: `python.rs` tests run inline
modules, and the bridge test (`sources/x/mod.rs`) runs `bridge.py` against a stub `twscrape`.
One test asks X for real and is ignored by default:
`cargo test --test x -- --ignored --nocapture` (`X_LIVE_QUERY` sets the search).

To change the Python dependencies, edit `python/requirements.in` and recompile the pins in
`server/`: `uv pip compile --universal --generate-hashes --python-version 3.10
python/requirements.in -o python/requirements.txt`. The Docker build installs with
`--require-hashes --only-binary=:all:`, so every package needs a wheel for musl.

CI: `.github/workflows/docker.yml` builds the image (linux/amd64) on every push to `main` and
pushes it to GHCR as `ghcr.io/ethanc/overlord:latest`. It keeps only that image: it pushes
without attestations (one manifest per image) and then deletes every untagged version. It
uploads no build artifacts.

### Docker dev session with hot reload

To iterate on the front end without a local Rust or Node toolchain, run the whole stack
from `compose.dev.yaml` with the `app` profile. It needs only Docker.

```sh
docker compose -f compose.dev.yaml --profile app up -d --build
docker compose -f compose.dev.yaml logs -f web   # wait for "VITE ... ready", then Ctrl+C
```

Open http://localhost:5173 (published on 127.0.0.1 only). The stack has three services:

- `db`: the same Postgres (and `pgdata` volume) as the Postgres-only setup above.
- `server`: the production image built from `Dockerfile` (tagged `overlord:dev`). It applies
  migrations at startup. Its port is not published; only Vite talks to it, as `server`, which
  `OVERLORD_ALLOWED_HOSTS` allows. (It runs its own page renderer too, which nothing uses.)
- `web`: `node:26-alpine` running `pnpm dev` on the bind-mounted `web/`, with
  `OVERLORD_API_URL=http://server:8080`: Vite renders the pages, reading the API there, and
  proxies `/api` there. Reading the bind mount is slow, so loading the page's modules takes
  about ten seconds after Vite starts; Vite does it at once (`server.warmup` in
  `vite.config.ts`), and a page opened before it is done waits for it. Its `node_modules` lives in the named volume
  `web_node_modules`, because the host's copy holds native binaries for the host OS. The
  first start runs `pnpm install` and takes a minute. File events do not cross a Docker bind
  mount on Windows and macOS, so `OVERLORD_WATCH_POLL=1` makes Vite poll (`vite.config.ts`).

While iterating:

| Change | What to do |
|---|---|
| Anything in `web/src` | Nothing: Vite hot-reloads the page. |
| `vite.config.ts` | `docker compose -f compose.dev.yaml restart web` |
| `package.json` / `pnpm-lock.yaml` | `docker compose -f compose.dev.yaml restart web` (reinstalls on start) |
| Anything else in `server/` (Rust, migrations, `bridge.py`, Python requirements) | `docker compose -f compose.dev.yaml --profile app up -d --build server` |
| `X_COOKIES` or `GITHUB_TOKEN` in `.env` | `docker compose -f compose.dev.yaml --profile app up -d server` (compose passes it on) |

**Always rebuild the server image after changing anything in `server/`**, before you look at
the change in the app or call the work done. The `server` service runs the built image, not
your files: `cargo test` and `cargo run` passing say nothing about it, and until it is rebuilt
the app silently keeps the old behaviour. Do it when the stack is not running too: the same
command starts it. Then confirm the change in the running app at http://localhost:5173, not by
the tests alone: look at what it changed, with a temporary widget where none shows it (removed
afterwards), and say what was seen. Check that the container is newer than your change
(`docker ps` shows when `overlord-dev-server-1` was created). A source's change to its
payload reaches stored items only when the source emits them again; most sources re-emit only
recent items.

The dashboard in the dev database (the stack's `db`, database `overlord`) is there to be
changed: add, change and remove its widgets, and change its settings, as a task needs
(demo feeds to look at a change, another theme, the lock), without asking first. Leave it
alone only when explicitly told not to edit it. The maker said so on 2026-12-23. This goes
for the dev database alone.

Run the web checks inside the container, so they use its Linux dependencies:
`docker compose -f compose.dev.yaml exec web pnpm verify` (or `pnpm fmt`). The Rust checks
run on the host as usual; `cargo test` uses the stack's Postgres on 127.0.0.1:5432. Logs:
`docker compose -f compose.dev.yaml logs -f web server`. The container runs as root, so on
a Linux host the files it writes into `web/` (`.svelte-kit/`, `build/`) are owned by root.

While this stack runs, run **no** `pnpm` script in `web/` on the host (`check`, `build`,
`verify`, `dev`, `preview`). `web/` is bind-mounted, and `svelte-kit sync` on the host
rewrites `web/.svelte-kit/generated` with the host's package paths (pnpm on Windows shortens
the `.pnpm` folder names), so the container's Vite fails with "Failed to resolve import
.../error.svelte". To recover, `docker compose -f compose.dev.yaml restart web` (`svelte-kit
sync` alone does not rewrite `generated/dev`). Stop anything that serves or holds files in
`web/build/` before building in the container: on Windows an open file makes the build fail.

Tear down when you are done. Each step goes further than the one before:

```sh
# Stop and remove the containers; the volumes (dashboards, installed packages) stay.
docker compose -f compose.dev.yaml --profile app down

# Also delete the volumes: the dev DATABASE (all dashboards and feeds) and web_node_modules.
docker compose -f compose.dev.yaml --profile app down -v

# Also delete the built server image and Docker's build cache (cargo and pnpm caches).
docker image rm overlord:dev
docker builder prune
```

`down` without `--profile app` stops only `db` and leaves `server` and `web` running and
orphaned, so always pass the profile. To keep Postgres for `cargo test` but stop the app,
use `docker compose -f compose.dev.yaml stop web server`.

## Server rendering

The web app is built with `adapter-node` (`pnpm build` writes `web/build/`: the renderer
`index.js` and the browser's files in `client/`). `OVERLORD_WEB_DIR` points the server at such
a build:

- **Files.** `client/` is served from disk (`server/src/web/mod.rs`): `/_app/immutable` cached
  forever, the rest (`web/static`'s files among them) revalidated. The build leaves a `.br` and
  a `.gz` copy beside each script, style and other text file, compressed as well as can be; a
  browser that accepts one gets that copy as it is (about 15% smaller than the compression
  layer makes of the file, at no cost per request). Any other path is a page.
- **The renderer.** At startup the server runs `node <OVERLORD_WEB_DIR>/index.js`
  (`OVERLORD_NODE`, default `node` on `PATH`) on a free port of `127.0.0.1`
  (`web/renderer.rs`), restarts it with backoff (1 s doubling to 30 s, reset after a minute of
  running) whenever it exits, and stops it on shutdown. It keeps an idle connection to it
  for 4 s (`IDLE_CONNECTION`), less than the 5 s after which Node closes one. It passes it only the variables it
  needs: `HOST`, `PORT`, `OVERLORD_API_URL` (this server's own address) and a few system ones
  (`PATH`, `TZ`, ...); `X_COOKIES` and the database's never reach it.
- **Pages.** Page requests are passed on to the renderer, with the browser's host and scheme in
  `X-Forwarded-Host` and `X-Forwarded-Proto` (unless a proxy in front set them), which
  adapter-node reads (`HOST_HEADER`, `PROTOCOL_HEADER`). The answer is streamed back and
  compressed here. While the renderer starts, a request waits for it up to 10 s, then gets a
  503 page that reloads itself. Pages pass the host guard like the API, since they hold the
  dashboard's data.
- **Data.** `routes/+page.server.ts` loads the page's `DashboardSnapshot`
  (`dashboard/snapshot.ts`: the dashboard, widgets and sources, plus the newest page of every
  feed and the list of every list source shown; a feed that fails is left out) through
  `createApi(fetch)`. `hooks.server.ts` sends those `/api` requests to `OVERLORD_API_URL`
  (`src/env.ts`; `pnpm dev` takes it from the environment, as its proxy does), asking for
  uncompressed answers (`Accept-Encoding: identity`; Node's `fetch` asks for gzip otherwise,
  and compressing a dashboard's feeds for the renderer next door to decompress them doubled
  the time it took to load them). It also reads the
  sidebar's cookie and guesses whether the browser is a phone (`grid/device.ts`:
  `Sec-CH-UA-Mobile`, else the user agent), so the page starts in the layout it will show, and
  reads the window's height from the `view_height` cookie (`dashboard/view.ts`: the page saves
  it there once it runs and when the window is resized; 1080 without one), so feeds render the
  rows that fill their widgets (`dashboard.initialView`).
  Responses are `no-store`. `handle` (`hooks.server.ts`) has the page preload the fonts nearly
  all text is set in (the Latin subsets of Inter and of JetBrains Mono, `TEXT_FONTS`) with its
  scripts and styles, so the first layout is set in them instead of being done again when a
  font arrives; the other subsets load when text needs them.
- **Hydration.** `+page.svelte` hands the snapshot to `DashboardStore.start`, on the server and
  again in the browser, which therefore render the same. Until `hydrated()` (the page's
  `onMount`), `dashboard.initialRender` is true and `feedSeed(id)`/`listSeed(id)` return the
  snapshot's items: widgets create their `FeedStore`/`ListStore` with them, so nothing is
  loaded twice (a seeded store skips its first load and waits for `subscribed`).

Rules for web code, since every component also runs in Node:

- Read nothing of the browser (`window`, `document`, `screen`, `localStorage`, `matchMedia`)
  while a component or module initialises; do it in effects, attachments or handlers, or guard
  it with `browser` from `$app/env`. `MediaQuery` takes a `fallback` for the server.
- Render the same on the server and in the browser while hydrating: what depends on the window
  must wait for an effect, be left to CSS or use the same assumption on both sides while
  `dashboard.initialRender` (the feed's first rows: `dashboard.initialView`, the window as the
  server was told of it). What must be right
  in the first paint can't wait for an effect: the grid's width depends on the screen's, so
  `app.html` sets `--screen-width` (`screen.availWidth`) and `--screen-columns` (the columns
  that screen shows, see "Columns" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)) in an inline script before the page
  is drawn, and `Grid` lays itself out in CSS from them (falling back to `100vw` and 48), the same
  string on both sides; its `measure` keeps the variables current.
- Module state is shared by every request the renderer serves. A shared store must not be kept
  there on the server (`feedStore` and `listStore` make one per call when `!browser`:
  `sharedStores` in `feeds/live.svelte.ts`), and
  nothing may start timers or requests there (`DashboardStore.applyLayout` saves nothing).
  It also lives as long as the renderer, for days: a value read once when a module loads is
  stale by then, and nothing refreshes it (`createSubscriber` does nothing on the server), so
  `clock.now` (`time.svelte.ts`) reads the time itself when `!browser`.
- The service worker (`src/service-worker/index.ts`, built to `/service-worker.js` and
  registered by SvelteKit on load) shows the feed widgets' desktop notifications and brings
  the app forward when one is clicked. It caches nothing and has no `fetch` handler, so every
  request goes to the network as without it; a new version takes over at once (`skipWaiting`,
  `clients.claim`). It runs in a worker: the app's `tsconfig.json` leaves its folder out, and
  `pnpm check` checks it with `tsc -p src/service-worker` (WebWorker types). Add caching only
  with a plan for stale pages: the Rust server serves `/service-worker.js` with `no-cache`.
  `pnpm dev` finds the service worker when it starts: restart it after adding one.
- A dependency whose ES modules Node cannot load as they are (imports without extensions,
  such as gridstack's) goes in `ssr.noExternal` (`vite.config.ts`).

## Conventions

**General**
- Keep the public seams small and typed. New behaviour goes behind the existing
  registries (sources, widgets), not into `+page.svelte` or `api/mod.rs` switch statements.
- README.md is for people running Overlord: what it does, how to set it up and how to
  configure it, in few words and in the brand's voice (`brand/style-guide.md`, "Voice and
  tone": facts, nobody addressed). Anything about developing Overlord belongs in this file.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/):
  `<type>(<optional scope>): <summary>`, e.g. `feat(feed): animate new items` or
  `fix(grid): stop scrolling past the last widget`. Types: `feat`, `fix`, `refactor`,
  `perf`, `docs`, `test`, `build`, `ci`, `chore`, `style`, `revert`. Use the imperative,
  lowercase summary without a trailing period; mark breaking changes with `!` after the
  type and a `BREAKING CHANGE:` footer.

**Rust**
- Edition 2024. Handlers return `Result<_, AppError>`. Use the `ApiJson`, `ApiPath` and
  `ApiQuery` extractors so bad input gets JSON errors.
- SQL is runtime-checked (`sqlx::query_as`), so builds need no database. sqlx 0.9 only accepts
  `&'static str` SQL. Share column lists with `macro_rules!` + `concat!` (see `db/widgets.rs`),
  never with `format!`.
- A read of something under a feed checks the owner in the same query, not in one before it
  (`db::items::page`, `db::lists::get`: `None` when the user has no such feed).
- Scope every user-owned query by `user_id`: join through `dashboards` for widgets, use
  `feeds.user_id` for feeds.
- Ids are UUIDv7, generated in Rust. `feed_items.id` is a `bigint` identity column, and the
  JSON number is safe because ids stay far below 2^53.

**Web**
- Svelte 5 runes only, and TypeScript everywhere.
- Import `$lib` code through the `#lib/*` subpath import **with the file extension**
  (`#lib/api/client.ts`, `#lib/feeds/store.svelte.ts`). Relative imports are fine inside a
  folder.
- Shared reactive state lives in classes with `$state` fields (`*.svelte.ts`).
- Prefer `$derived` to `$effect`. Use `{@attach}` for DOM integrations.
- A store method meant to be called from `$effect` (such as `LiveStore.retain`) must wrap its
  body in `untrack`. Otherwise the state it reads becomes a dependency of the caller's effect,
  and the effect re-runs every time the method changes that state.
- Tests that use runes are named `*.svelte.test.ts`. Vitest resolves `svelte` to its browser
  build (`vite.config.ts`), so `$effect` and `untrack` behave as in the app.
- Style with Tailwind utilities and shadcn-svelte's theme tokens (`bg-background`,
  `bg-card`, `bg-popover`, `text-muted-foreground`, `border-border`, `bg-accent` for hover,
  `bg-primary`, `text-destructive`, `rounded-md`, ...), plus `text-dim-foreground` (what
  Overlord reports at rest: timestamps, counts), `success`, `warning`, `info`
  (blue; the three are a post's own colours, for a note or a badge, and stay out of Overlord's
  own controls; `success` is also a working feed's light, and `info` the colour of a link in
  a post's text or a list row's description, and the fill of what a search found there) and the `syntax-*` colours of highlighted code. Don't
  hard-code colours, and put no opacity on a text colour (`text-muted-foreground/70` is a
  colour nobody checked: use the next one down, `text-dim-foreground`). `tick` (gold) and
  `signal` (amber) are kept for the widget frame's corner ticks and for a stalled feed's light
  and a frame lit by an arrival: never use them for anything else. `--input` is a form
  control's boundary, at 3:1 against every surface, so it is not a fill: fill with `muted`
  (shadcn-svelte's `dark:bg-input/30` fills are changed to it in `ui/button`, `ui/input`,
  `ui/textarea`, `ui/select` and `ui/radio-group`; a switch's track keeps `input`, being its
  only boundary). The values and their rules are `brand/style-guide.md`'s ("Colour");
  `brand/design-system.md` maps them to the code. Change the theme in `src/app.css`, which has
  two tiers: the neutral scale (`--n-0` to `--n-1000`, read only by the roles) and the roles,
  under shadcn-svelte's names, one block a theme. The light roles are on `:root`; the dark
  values apply under `prefers-color-scheme: dark`, and each
  dashboard theme other than `system` (see "Themes" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)) sets every role itself under
  `:root[data-theme='<theme>']`. The `-foreground` and `--sidebar-*` variables that only repeat
  a role are declared once, as references to it. `dark:` means the dark colours are in use: a dark system, or a
  dark theme (`@custom-variant dark` in `app.css`). `app.css` must keep importing `tw-animate-css` and
  `shadcn-svelte/tailwind.css`: the components rely on their animations and variants
  (`data-open:`, `data-checked:`, `data-horizontal:`, ...). Merge class lists with `cn()` from
  `#lib/utils.ts`.
- UI primitives are shadcn-svelte components (style `vega`, see `web/components.json`) in
  `components/ui/<name>/`, built on Bits UI. Use them (`Button`, `Dialog`,
  `DropdownMenu`, `ContextMenu`, `Popover`, `HoverCard`, `Select`, `Collapsible`, `Calendar`, `RadioGroup`, `Input`, `Textarea`, `Switch`, `Slider`,
  `Label`, `Spinner`, `Skeleton`, `Chart`) rather than native controls or Bits UI directly. `Chart`
  draws with LayerChart, about 110 KB compressed: import it only from a component that is
  loaded on demand, as `kit/StockChart.svelte` is. Add one with
  `pnpm dlx shadcn-svelte@latest add <name>` in `web/`, then rewrite its `$lib/....js` imports
  to `#lib/....ts` and run `pnpm fmt`. The code is ours: local changes are fine, marked with
  an `Overlord:` comment (e.g. `ui/slider` puts the accessible name on the thumbs), and
  adding a primitive again means restoring them.
- `components/SimpleSelect.svelte` (value + options) and `components/Field.svelte` (label,
  help text) cover the common form cases. `components/ChoiceCards.svelte` picks one of a few
  values from a row of cards, each with a small picture of its option (a `preview` snippet,
  drawn in `currentColor`) above its label; it is a shadcn `RadioGroup` of `RadioGroup.Card`s
  (an Overlord part of `ui/radio-group`). Wrap it in a `Field` with `group` and name it with
  `aria-labelledby="{id}-label"`.
- Type has two families, one per speaker (`brand/style-guide.md`, "Typography"): Inter
  (`font-sans`, the default) for what people wrote and what the user set, JetBrains Mono
  (`font-mono`) for what Overlord measured or generated: timestamps, counts, durations, error
  and empty lines, code. Four styles fix face, size, case and tracking together and are
  utilities in `app.css`: `type-title` (11 px Inter capitals: a widget's title, the dashboard's
  name, a settings section's heading), `type-report` (12 px mono: the line of a `Report`),
  `type-figure` (11 px mono, tabular: a timestamp, a count) and `type-label` (10 px mono
  capitals: the label over a report). Everything else is `text-sm` (the body's), `font-semibold`
  for a name, or `text-xs text-muted-foreground`. A `type-*` class carries no colour (add a
  role: `type-figure text-dim-foreground`, or `text-muted-foreground` on a fill) and goes on an
  element with no other size or weight class: which of the two would win is not defined.
  Capitals are set by the style, never typed. No size outside these, nothing under 10 px, and
  weights 400, 500 and 600 only (mono: 400 and 500).
- An empty, failing or unavailable state of a widget is a `widgets/Report.svelte`: one mono
  line, under an `ERROR` label with the time and inside a `destructive` outline when
  `tone="error"`, with one `action` after it (Retry). A stalled feed (a rate limit) is a plain
  one: nothing failed. No icon and no picture, and never a
  state shown by colour alone. Loading is the centred `Spinner`. A widget showing a feed's
  data gets all of them from `widgets/LiveBody.svelte` (see
  [Recipe: add a widget type](#recipe-add-a-widget-type)).
- Tooltips use `components/SimpleTooltip.svelte` (shadcn Tooltip), never the `title`
  attribute. It mounts the tooltip only when its trigger is first pointed at or focused (the
  trigger is then rendered anew, refocused or sent the pointer's move, and the tooltip opens
  as usual); until then the trigger gets a closed tooltip's props. Spread the `child` snippet's `props` onto the trigger element; pass event handlers
  to `SimpleTooltip` so they are merged with its own. Give non-interactive triggers
  `tabindex={-1}`. A trigger may sit in a line of text (a time in `RichSpans`): the tooltip,
  once mounted, leaves no whitespace beside it.
- Icons come from `@lucide/svelte/icons/<name>`. Import each icon by its own path so the
  bundle stays small.
- `oxlint` and `oxfmt` replace ESLint and Prettier: tabs, single quotes, width 100.

**Performance** (measured with Playwright on a production build; these were real problems)
- Feeds hold up to 1000 rows. Per-row work must not scale with what is loaded: item renderers
  mount only near the viewport (`widgets/feed/FeedRow.svelte`), so keep anything expensive
  (tooltips, timers, clock reads, observers) inside the item component, never on the `<li>`.
- Don't read layout (`scrollTop`, `getBoundingClientRect`, `offsetHeight`, `clientHeight`,
  `getComputedStyle`) in code that runs per row or per mount: each read after a DOM change
  forces a synchronous layout. Keep a cached flag up to date from events instead (e.g.
  `atTop` in `FeedWidget`, updated on scroll).
- Build `Intl` formatters once at module level (`time.svelte.ts`); constructing one per call
  dominated rendering. Likewise, parse once and cache (`merge.ts` caches sort keys per item).
- Per-frame pointer work (`pointermove`, `requestAnimationFrame`) must only change
  `transform`/`opacity` or a few custom properties, write only values that changed, and
  never `querySelectorAll` the grid or repaint a full-grid layer (masks and gradients
  repaint the whole element when a custom property they use changes).
- Hydrating the server's page is one task: everything rendered on the server is set up at
  once before the page responds. Set-up per row mattered most there (a Bits UI tooltip per
  timestamp, metric and badge made it about 700 ms; `SimpleTooltip` now mounts on first use),
  and so did reading layout while it runs (`FeedWidget` takes a new list to be at the top
  rather than reading `scrollTop`).
- Avoid animating layout properties (`left`, `top`, `width`, `height`), on load and in feeds,
  where items arrive all the time: move what an insertion pushes aside with a transform (the
  feed's arrival slide, `arrive` in `FeedWidget`). gridstack's
  `animate` is turned on only after the first layout is drawn (`grid/Grid.svelte`): on at
  init, every widget slid in from the left while the feeds loaded.
- No `backdrop-filter` (`backdrop-blur-*`) on anything a feed row shows at rest: each one is a
  compositor layer of its own (and another for what overlaps it), and with a blurred play
  button on every video tile, every frame the page drew cost twice the time to layerize. Keep
  it for what shows one at a time (a hovered video's play button, the media viewer).
- Code only a dialog or rarely opened UI needs is loaded with a dynamic `import()` and
  prefetched when idle (see the dialogs in `+page.svelte` and `loadWidgetSettings` in
  `widgets/WidgetHost.svelte`), keeping the first load small.

## Recipe: add a data source

A source has a server half (how items are fetched) and an optional web half (how items look).
Use `demo` as the reference: `server/src/sources/demo.rs` and `web/src/lib/sources/demo/`.
(It takes no configuration; the example below shows config fields.)

### 1. Server: implement `Source`

Create `server/src/sources/<id>.rs` and declare it in `sources/mod.rs` (`pub mod <id>;`):

```rust
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use ts_rs::TS;

use super::{ConfigField, FeedContext, NewItem, Source, SourceMeta};

pub struct HackerNewsSource;

#[derive(Deserialize)]
struct Config { list: String, interval_seconds: u64 }

/// Payload stored in `feed_items.payload`; exported to TypeScript.
#[derive(Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HackerNewsStory { pub title: String, pub url: Option<String>, pub score: u32 }

#[async_trait]
impl Source for HackerNewsSource {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "hackernews".into(),            // stable, [a-z][a-z0-9_-]*; stored in the DB
            name: "Hacker News".into(),
            description: "Stories from a Hacker News list.".into(),
            fields: vec![
                ConfigField::select("list", "List", &[("top", "Top"), ("new", "New")]).default("top"),
                ConfigField::integer("interval_seconds", "Refresh (seconds)", 30, 3600).default(120),
            ],
        }
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let config: Config = ctx.config_as()?;
        let mut ticker = ctx.ticker(Duration::from_secs(config.interval_seconds));
        while ticker.tick().await {                // false once the feed is stopped
            let items: Vec<NewItem> = fetch(ctx.http(), &config).await?; // error => restart with backoff
            ctx.emit(items).await?;
        }
        Ok(())
    }
}
```

Then register it in `SourceRegistry::builtin(config)` (`sources/mod.rs`):
`registry.register(hackernews::HackerNewsSource);`. A source that needs something from the
environment (an API key, a path) takes it from `config` there, as the X sources do.

What you get for free:

- **Config.** `fields` define the form the web app renders, so you write no front-end code.
  Field kinds are `text`, `integer`, `number`, `boolean`, `select`, `date` (a calendar
  date as `YYYY-MM-DD`, picked from a calendar: `components/DatePicker.svelte`) and `terms`
  (`ConfigField::terms(key, label, TermsJoin::Any | All)`: a string of terms, edited one at a
  time as chips, each given `.prefix(..)` if set, such as `@` for account names or `#` for hashtags; see "Term lists" under [Front-end behaviour](#front-end-behaviour-worth-knowing)), with the
  builders `.required()`, `.default(v)`, `.help(..)`, `.placeholder(..)`, `.multiline()`,
  `.max_length(n)`, `.slider()` and `.step(n)` (a number shown as a slider between its min
  and max, in steps of `n`), `.zero(label)` (a number field whose 0 means something of its
  own, such as "Auto": 0 is then accepted below the min, and a slider has it as its first
  position, one step below the min, shown as the label; `sliderScale` in `sources/config.ts`)
  and `.group(heading)`: neighbouring fields with the same group form one
  collapsible section of the form (open at first when it holds a value that is not the
  default), which keeps a long form short, and `.row(heading)`: neighbouring fields of a group
  with the same row share one line under that heading, each under its own (smaller) label,
  such as "Likes" with "Minimum" and "Maximum" (messages name them "Likes: Minimum",
  `ConfigField::name`). A number field's `.at_least(key)` keeps it at or above another number
  field while both are set (a maximum and its minimum): normalization refuses it otherwise,
  and the form (`rangeProblems` in `sources/config.ts`) marks both boxes invalid, says so under
  the line at once and disables Save. Input is normalized before it reaches you: defaults are applied, strings
  trimmed, numeric strings coerced and unknown keys dropped. A `terms` field holds each term
  once: one that repeats an earlier term of its field is dropped (`unique_terms` in
  `sources/schema.rs`: in any case, with or without the field's prefix and, in an `any` field,
  a leading `-` or `+`; terms are split as the form splits them). A value without a repeat is
  kept as written; one with a repeat is the terms left, a space apart. An `all` value with a
  bare `OR` is left alone, since `OR` binds the terms beside it. Migration `0007_unique_terms`
  spells the rule out again in SQL for the configs stored before: change both together. Put cross-field rules in
  `Source::validate`. Normalization is also how widgets with an identical config end up
  sharing a feed. To give every widget its own feed instead (e.g. random data), override
  `Source::shared` to return `false`. A config with an upstream limit (the length of a
  search) reports it from `Source::budget` as a `ConfigBudget` (`label`, `text`, `used`,
  `limit`, `editable`): the widget's settings ask `POST /sources/{id}/check` as the form is
  edited, show the count, a bar and the text in a code block under the form, and refuse to
  save past the limit. `validate` must refuse such a config too. With `editable`, the code
  block is a text area and the source implements `Source::apply_text`, which sets the config
  from the edited text (the check's `text`); the form then shows the fields it set, so the
  text and the fields follow each other. Adding a field with a default to a source that
  has stored feeds changes their normalized config: add the default to them in a migration.
- **Match terms.** A source that searches says what it finds its items by:
  `Source::match_terms(&config)` returns the words and phrases of the search (a word, a
  phrase with its words a space apart, or a word with its `#`, `@` or `$`; no operators, no
  quotes, nothing the search excludes). They go to clients as `Feed.match_terms`
  (`SourceRegistry::describe` fills them in wherever the API returns a widget; they are not
  stored), and a widget may mark them in an item's text (`kit/match.ts`, see "Search
  highlights" under [Front-end behaviour](#front-end-behaviour-worth-knowing)). Empty by
  default.
- **`FeedContext`.**
  - `config_as::<T>()` reads the config into a typed struct.
  - `http()` is a shared `reqwest` client: rustls, gzip/brotli, 10 s connect and 30 s total
    timeout, `Overlord/<version>` user agent.
  - `emit(Vec<NewItem>)` stores and pushes items and sets the status to `ok`. The first emit
    of a source started for a watcher is stored but not pushed: clients are told to load the
    feed again (`resync`), so what was posted while nobody watched is not announced as new.
  - `set_list(Vec<ListItem>)`, for a list source, replaces the feed's list and pushes it if it
    changed (see [List sources](#list-sources)).
  - `stall(message, ends_in)` reports that the source runs but gets nothing new for now (a
    rate limit): the status is `warning`, the light amber, and clients count down to the end
    if you know it, so leave the time out of the message. The next `emit` or `set_list`
    clears it.
  - `set_status(state, message)` reports any other health.
  - `load_state::<T>()` and `save_state(&T)` hold JSON state that survives restarts, such as
    cursors or since-ids.
  - `item(external_id)` reads back an item the feed has stored (`None` without one), for a
    source that must change part of a payload it no longer has the upstream item of (the X
    sources, when a broadcast in a stored post ends). Change it and `emit` it again.
  - `items(skip, limit)` reads back a stretch of the stored items, newest first, likewise (the X
    sources, to ask which posts were deleted).
  - `ticker(every)` and `ticker_at(start, every)` drive polling loops. They also tell clients
    when the feed refreshes next (`FeedStatus.due_at`), which the live light counts down to.
  - `sleep(d)` waits for a next refresh that comes `d` from now, told to clients like a
    ticker's, and returns `false` when the feed stops. `cancelled()` and `is_cancelled()` are for
    streaming sources (`tokio::select!` on `ctx.cancelled()`).
- **`NewItem { external_id, published_at, payload }`.**
  - `external_id` must be stable per upstream item, because it is the dedup key. Re-emitting
    the same id with a changed payload updates the item in place, and clients see the update.
  - `published_at` orders the feed.
  - `payload` is JSON, normally `serde_json::to_value(&YourPayload)?`.
- **Errors.** Returning `Err` from `run`, or panicking, marks the feed `error`, shows the
  message in the widget and restarts the task with backoff. Return `Ok(())` only when
  cancelled.
- **Watching.** `run` is called when the feed gets a watcher and dropped a minute after the
  last one left (see "Sources run on the server" under [Architecture](#architecture)), at
  whichever `await` it waits. So everything it holds must stop when dropped, what must
  outlast a run goes through `save_state`, and a `run` that starts catches up by itself: its
  ticker fires at once, and its saved cursor says how far back to read.

Rules for source authors:

- **Be polite upstream.** Respect rate limits and `Retry-After`. Keep minimum intervals sane in
  the field schema. Fetch only what changed (save cursors with `save_state`). Emit small
  batches.
- **Secrets never go in `config`.** Config is stored in plain text and returned by the API.
  Read API keys from environment variables (add them to `config.rs` as a `Secret`, whose
  `Debug` output hides the value, and to `.env.example`, and document them in README.md). If
  a key is missing, fail with a clear error that names the variable, never its value.
- **User-supplied URLs are an SSRF risk.** If a field takes a URL, allow only `http` and
  `https`, and keep in mind that the server can reach internal networks.
- **Payloads are rendered as text, never as raw HTML.** Don't `{@html}` upstream content in a
  renderer unless you sanitize it.
- **Formatted text goes in a `FeedText`** (`sources/rich_text.rs`), one of:
  - a plain string;
  - a list of `FeedSpan`s, runs of text that are each `bold`, `italic`, `underline`, `strike`
    (struck through), `code` (inline) and/or a `link` (`http(s)`, or `mailto:` and an email
    address alone, which the browser handles), in any mix: one span can be
    bold, italic and a link at once. A span may also state a `time`: the moment its text
    names ("6 hours ago", "Yesterday"). The web app shows the text as it is and tells the date
    and time in a tooltip, as a post's timestamp does. And it may have an `icon` (a `FeedIcon`:
    a `url` and, optionally, the moment `until` which it shows): a small picture right after its
    text, such as the one X shows after a campaign's hashtag. It is decoration, so the text
    must say everything without it;
  - a list of `FeedBlock`s, tagged by `type`: `paragraph` and `heading` (`level` 1 to 6) hold
    spans, `list` (bulleted, or numbered with `ordered` and an optional `start`) holds items
    that are each a list of blocks (so lists nest), `blockquote` holds blocks too, and `code` is
    a code block (`text`, optional `language` label).

  Build it with `FeedText::rich(["Read ".into(), FeedSpan::new("docs").bold().italic().link(..)])`
  (a time with `FeedSpan::new("6 hours ago").time(at)`, a picture with
  `.icon(FeedIcon::new(url).until(at))`)
  or `FeedText::blocks([FeedBlock::heading(2, [..]), FeedBlock::paragraph([..]),
  FeedBlock::bullets(["one", "two"]), FeedBlock::numbered(1, [..]), FeedBlock::blockquote([..]),
  FeedBlock::code(text, Some("rust"))])`
  (a list item converts from a `&str`, spans or blocks). A `String` or `&str` converts into
  plain text, so a payload field can switch from `String` to `FeedText` without touching stored
  items. Map an upstream format (HTML, Markdown, facets) to spans and blocks in the source: cut
  the text where the formatting changes. There is no HTML; line breaks in span text are kept.
  `GenericItem` renders a formatted body with no web code; your own renderer passes
  `feedText(payload.body)` (`kit/rich-text.ts`, always blocks, empty without text) to
  `<RichText blocks={...} />`, and only when it is not empty.
- **Text is optional.** A post may be media-only: make its text field an `Option<FeedText>`
  (`#[serde(default, skip_serializing_if = "Option::is_none")]`, `#[ts(optional)]`) and leave
  it `None` (the demo's `body`). Making an existing `FeedText` field optional keeps stored
  items readable. A renderer then shows the author line followed directly by the gallery
  (`GenericItem` and `Post` skip empty text).
- **A translation of the text goes in `translation: Option<FeedTranslation>`**
  (`sources/translation.rs`), beside the text it translates: a post's `body`, or a quoted
  post's `text` (`FeedQuote::translation`, each quoted post its own). It has the `text` in
  English (a `FeedText`, plain or formatted) and an optional `source_language`, the language
  the post was written in as a BCP 47 code (`ja`, `pt-BR`; a code that cannot be a language
  tag is left out). Build it with `FeedTranslation::new(text).source_language("ja")`. A source passes on a translation its upstream made (X's own, of a post), asking it for one where
  it must; it translates nothing itself, and the text stays in the payload as it was written.
  Leave out one that says what the text says. The web app shows it in the text's place while
  the dashboard translates posts, and gives the post a button that switches it between the
  two (see "Translations" under [Front-end behaviour](#front-end-behaviour-worth-knowing)); it
  shows none for a post without text, and cuts a quoted post's like its text. The field is
  left out of the JSON when absent, so stored items need no migration. `GenericItem` shows
  such a field with no web code and `Post` reads it; your own renderer calls
  `useTranslation()` (`kit/translated.svelte.ts`) as it is created, passes the text's blocks
  and `feedTranslation(payload.translation)` (`kit/translation.ts`, `undefined` without text)
  to `<PostText text={...} translation={...} />` in place of `RichText`, and shows
  `<TranslateButton translations={...} />` when the post came with any (`postTranslations`,
  `kit/post.ts`: its own text's and its quoted posts').
- **Pictures and videos go in `media: Vec<FeedMedia>`** (`sources/media.rs`), in display
  order. `FeedMedia` is tagged by `type`: `FeedMedia::Image(FeedImage)` (`url`, plus
  `width`/`height` when known, which reserve the gallery's space before it loads, `alt`, and
  `animated` for GIF/APNG/WebP/AVIF animations) or `FeedMedia::Video(FeedVideo)` (the same, plus `poster`, `duration` in seconds and
  `loop`, which starts it over when it ends, for a GIF delivered as a video file; MP4 or
  WebM files, no HLS/DASH). Build them with `FeedImage::new(url).size(w, h).alt(..)` (plus
  `.animated(true)` for an animated WebP or AVIF, which its URL does not reveal; GIFs and APNGs
  count as animated unless `.animated(false)`) or
  `FeedVideo::new(url).poster(..).duration(..).looped(true)` and `.into()`. A video that is a
  stream says so: `.stream(true)` (an HLS playlist, the one kind of stream shown: the web app
  loads nothing of it before it is played, plays it with the browser's own HLS player, opens
  the item's link where there is none, as in Firefox, and offers no download or frame of it),
  `.live(true)` while it is being broadcast (the tile says "Live" in place of a length; emit
  the item again once it has ended), `.views(n)` (how many watched it, or watch while it is
  live: "38.6K views", "31.2K watching") and `.audio(true)` for sound alone (an audio room: a
  row with a play button in place of a picture, which plays in the mini player). A picture or a video
  that is explicit says so, each item for itself: `.explicit(true)` (on a `FeedImage`, a
  `FeedVideo` or, for a flag that came with the post, a `FeedMedia`). The web app shows it
  blurred until it is clicked (see "Explicit media" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)); the flag is left out of the JSON
  when false, so stored items need no migration. At most `MAX_MEDIA` (20) are
  shown. URLs are `http(s)` or a path on the Overlord server (`/...`, e.g. files in
  `web/static/`); images may also be `data:image/` URLs. `GenericItem` renders such a field
  (or an older `images: Vec<FeedImage>` one) as a gallery with no web code; your own renderer
  uses `kit/Gallery.svelte` (see below).
- **Media is the original, or the best its upstream has**, everywhere it shows: a gallery's
  tile, a poster, an avatar, a link preview's or a poll's picture, a list row's picture and
  the media viewer alike. This is the maker's decision (2026-12-22: "We should be using
  original (or highest available) images everywhere", video included), taken knowing what it
  costs. So a source puts in the payload the address of the original, or of the largest size
  and the highest bitrate upstream offers, never a thumbnail, a "medium" size or a capped
  bitrate, even for a picture shown 24 px wide. Many upstreams serve a reduced size from the
  plain address and the original only when asked (X does: see `x/image.rs` under
  [X sources](#x-sources)): look at what the address returns, by its pixels, before taking
  it. Give `width` and `height` as the original's. The web app shows the payload's address
  as it is, in every place: no `srcset` of smaller sizes and no second, lighter address for
  rows. A source that changes the addresses it stores rewrites the stored ones in a
  migration (`0006_x_original_pictures`), since stored items are otherwise emitted again
  only while recent. Say what the change costs (bytes, decode time) when it is made, but do
  not trade the quality away for it.
- **Media whose address does not last is resolved when it is played**, not when it is
  emitted: a stored item must hold nothing that goes stale. Give the video the URL
  `/api/v1/media/<name>/<key>` and register a `MediaResolver` (`sources/resolve.rs`) under
  `<name>` in `SourceRegistry::builtin` (`registry.register_media(name, resolver)`). Its
  `resolve(key)` answers `Resolved::At(url)` (an `https` address, which the route redirects
  to), `Resolved::Nothing` (404) or `Resolved::Busy { retry_after }` (a rate limit: 503).
  The key comes from a URL anyone on the network can type: check it is one of yours before
  asking upstream with it, and never build a path or a URL of another host from it. The X
  sources' resolver is `x` (`x/stream.rs`: a broadcast's media key to its HLS playlist).
- **A note below an item goes in `note: Option<FeedNote>`** (`sources/note.rs`): plain `text`
  (line breaks kept), an optional `title` and a `tone` (`info`, the default, `warning` or
  `destructive`), for added context, a content warning or a correction. Build it with
  `FeedNote::new(text).title(..).tone(FeedNoteTone::Warning)`. The web app trims it and cuts
  the text past `MAX_NOTE_TEXT` (1000) and the title past `MAX_NOTE_TITLE` (100) characters.
  `GenericItem` shows such a field with no web code; your own renderer passes
  `feedNote(payload.note)` (`kit/note.ts`, `undefined` without text) to `<Note note={...} />`.
- **People tagged in a post's media go in `tagged: Vec<FeedUser>`**, beside the `media` they
  are tagged in (one list for the whole gallery, each person once), and a quoted post's in
  `FeedQuote::tagged`. Give each a `name`, a `handle` and their profile's `url`; the line that
  names them shows no picture and no badges. The web app names at most `MAX_TAGGED` (20,
  `sources/media.rs`) and skips whoever has no name or handle or is named already. The field
  is left out of the JSON when empty, so stored items need no migration. `GenericItem` shows
  such a field with no web code and `Post` reads it; your own renderer passes
  `taggedPeople(payload.tagged)` (`kit/tagged.ts`) to `<TaggedPeople people={...} />` right
  below the gallery, only when there are any.
- **What is disclosed about a post goes in `disclosures: Vec<FeedDisclosure>`**
  (`sources/disclosure.rs`): what its author or its network states about how it was made or
  why, such as "Made with AI". Each has a `label` (a few words) and a `kind` (`ai`, `paid` or
  `other`, the default), which picks its icon. Build one with
  `FeedDisclosure::new("Made with AI").kind(FeedDisclosureKind::Ai)`. A quoted post has its own
  (`FeedQuote::disclosures`). Pass on what upstream states, in the words its own client uses,
  and judge nothing; a longer remark is a `note`. The web app shows at most `MAX_DISCLOSURES`
  (4), cuts labels past `MAX_DISCLOSURE_LABEL` (100) characters and skips one without a label or
  repeating one. The field is left out of the JSON when empty, so stored items need no
  migration. `GenericItem` shows such a field with no web code and `Post` reads it; your own
  renderer passes `feedDisclosures(payload.disclosures)` (`kit/disclosure.ts`) to
  `<Disclosures disclosures={...} />` below the text and gallery, only when there are any.
- **Reply and repost context go in `reply: Option<FeedReply>` and `repost: Option<FeedRepost>`**
  (`sources/post_context.rs`). `FeedReply.to` lists the people the item replies to (the parent
  post's author first), `FeedRepost.by` those who reposted it (the one who brought it into the
  feed first). Each person is a `FeedUser`: a `name` (empty for someone known by handle alone,
  never the handle in its place: a display name may be the same word, and these lines write
  `@handle` only for want of a name) and optional `handle` (without `@`),
  `avatar` URL, `avatar_hue` and profile `url` (`http(s)`; the person's name links to it, as
  an author and as the one a context line names). Both take an optional `url` (`http(s)`): the parent post, or
  the repost or reposter. Build them with
  `FeedReply::new([FeedUser::new(name).handle(..).avatar(..)]).url(..)` and
  `FeedRepost::new([...])`. The web app skips people without a name or handle, drops unsafe
  URLs and shows no line when nobody is left. `GenericItem` shows such fields with no web code;
  your own renderer passes each of `postContexts(payload)` (`kit/post-context.ts`: the repost,
  then the reply) to `<PostContext context={...} />` above the post. Give a reply's `url`
  exactly as the parent post's own payload has it in `url`: a feed takes a thread by it (a
  reply to the item before it, by the same author; see "Threads" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)), and a link that differs by a
  letter makes none.
- **Badges beside a person's name go in `badges: Vec<FeedBadge>`** (`sources/badge.rs`), on a
  `FeedUser` or a field of the same name in your own author type, in order: a `label` ("Verified",
  "Bot"; the tooltip and accessible name), an optional `icon` (`check`, `bot`, `shield`, `star`,
  `crown`, `lock`, `building`), an optional `image` (a square picture, such as an
  organization's logo or avatar, shown small: give the original, as for any picture;
  `http(s)`, `data:image/` or a server path) and a `tone` (`muted`, the
  default, `info`, `success`, `warning` or `destructive`). A badge shows its picture, else its
  icon, else its label as a small tag. Build them with `FeedBadge::verified()` (a blue check) or
  `FeedBadge::new(label).icon(FeedBadgeIcon::Shield).image(..).tone(FeedBadgeTone::Warning)`.
  A badge that stands for an account, such as the organization a person belongs to, says which:
  `.account(handle, url)`; resting on it then previews that account's profile, asked of the
  source's `ProfileResolver`, in place of the tooltip, and the badge is a link to its page.
  The web app shows at most `MAX_BADGES` (4), cuts labels past `MAX_BADGE_LABEL` (40) characters
  and skips badges without a label or repeating one. A quoted post's author shows them with no
  web code; your own renderer passes `feedBadges(payload.author.badges)` (`kit/badge.ts`) to
  `<UserBadges badges={...} />` after the author's `ProfileLink`, never inside it: a link cannot
  hold a badge that is one.
- **A quoted (child) post goes in `quote: Option<FeedQuote>`** (`sources/quote.rs`): another
  post the item references, shown inside it below its text and gallery. It has an `author`
  (a `FeedUser`), optional `published_at`, `text` (a `FeedText`, plain or formatted; line
  breaks kept), `media`
  (`Vec<FeedMedia>`) and a `url` (`http(s)`) to the quoted post. Build it with
  `FeedQuote::new(FeedUser::new(name).handle(..)).published_at(..).text(..).media(..).url(..)`.
  A quote that is no post says what it is: `.kind(FeedQuoteKind::Broadcast)` or
  `.kind(FeedQuoteKind::Space)` (an audio room). Give it a title: it is then laid out like an
  article, its video in the cover's place, and named for what it is ("Broadcast by …", "Open
  Space").
  A quoted post may quote a post in turn: `.quote(inner)` (another `FeedQuote`, of any kind),
  shown inside its card. That one holds none (`.quote` drops what `inner` quotes), so an item
  shows three posts at most. A quoted post that cannot be shown is
  `FeedQuote::unavailable(reason)` (`FeedQuoteUnavailable`: `unknown`, `deleted`, `private` or
  `blocked`), plus `.url(..)` if known: the web app shows "Quoted post unavailable" in its place,
  as it does for a quote without an author name or handle, or without a title, text or media. It
  cuts the text past `MAX_QUOTE_TEXT` (1000) characters. A long-form post, such as an article, has
  a `.title(..)` (cut past `MAX_QUOTE_TITLE`, 200 characters): its card shows its media (the
  cover), the title and its text clipped to six lines with an ellipsis, and no author line when
  its author is the item's own. Your renderer passes the item's author
  (`feedUser(payload.author)`) to `<QuotedPost postAuthor={...} />` for that.
  `GenericItem` shows such a field with no web code; your own renderer passes
  `feedQuote(payload.quote)` (`kit/quote.ts`: the post or the unavailable state, `undefined`
  when the field is no object) to `<QuotedPost quote={...} />`.
- **A preview of a linked page goes in `link_preview: Option<FeedLinkPreview>`**
  (`sources/link_preview.rs`): a page the item links to, such as a shared article, shown inside
  it below its text and gallery as a card that opens the page. It has a `url` (`http(s)`) and
  optional `title`, `description`, `site_name` and `image` (a `FeedImage`; give its size, which
  sets the picture's aspect before it loads). Build it with
  `FeedLinkPreview::new(url).title(..).description(..).site_name(..).image(FeedImage::new(..).size(w, h))`.
  Fill it from what the upstream API gives (or the page's Open Graph tags, fetched by the
  source on the server, never by the browser). The web app shows none without an `http(s)`
  link or without a title, description or picture; it names the site by the link's host
  without a `site_name`, puts text on one line and cuts the title past `MAX_LINK_TITLE` (200)
  and the description past `MAX_LINK_DESCRIPTION` (500) characters. `GenericItem` shows such a
  field with no web code; your own renderer passes `feedLinkPreview(payload.link_preview)`
  (`kit/link-preview.ts`, `undefined` when there is nothing to show) to
  `<LinkPreview preview={...} />`.
- **Poll results go in `poll: Option<FeedPoll>`** (`sources/poll.rs`): the options of a poll
  the item asks, shown inside it below its text and gallery as a bar chart. Read-only: nobody
  votes from Overlord. Each `FeedPollOption` has an optional `label`, `emoji` (shown before the
  label, or alone), `votes` and `image` (a `FeedImage`: a picture of the choice, shown as a
  thumbnail before its bar, which opens it in the media viewer; without an `alt` the viewer
  describes it by the option's label); the poll an optional `total_votes` (the number of
  voters) and `ends_at`. Build it with
  `FeedPoll::new([FeedPollOption::new().label(..).emoji(..).votes(n).image(FeedImage::new(..).size(w, h)),
  "Spaces".into()]).total_votes(n).ends_at(..)`. An option's share is of `total_votes` when it is
  at least every option's votes (so a poll with several choices per voter may add up to more
  than 100%), else of the options' votes added up; an option without `votes` has no bar. The
  web app shows no poll without an option, at most `MAX_POLL_OPTIONS` (10), cuts labels past
  `MAX_POLL_LABEL` (100) characters and names an option with neither label nor emoji "Option
  N". Re-emit the item to update the counts. `GenericItem` shows such a field with no web code;
  your own renderer passes `feedPoll(payload.poll)` (`kit/poll.ts`, `undefined` without an
  option) to `<PollResults poll={...} />`.
- **An animation of a count goes in a field of its own, a `FeedAnimation`**
  (`sources/animation.rs`), such as `like_animation: Option<FeedAnimation>` on `XPost` and
  `DemoPost`: a Lottie file the source gives the likes of some posts, which the web app plays
  once over the count's icon (see "Like animations" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)). It has the file's `url`
  (`http(s)` from a host that answers CORS, or a server path) and, optionally, the moment `until` which
  it plays: `FeedAnimation::new(url).until(at)`. The web app plays no file longer than 5 s or
  larger than 1 MB, and none that needs a picture or a font from elsewhere (`isPlayable`,
  `kit/metric-animation.ts`). Left out of the JSON when absent, so stored items need no
  migration. The renderer passes `feedAnimation(payload.like_animation)` as the `animation` of
  the count's `PostMetric`.
- **A traded asset an item names goes in `stock: Option<FeedStock>`** (`sources/stock.rs`): a
  stock, a fund or a coin its text names by its ticker, shown inside the item below its text,
  gallery and poll as a card. It has a `symbol` (the ticker without its `$`, in capitals: a
  letter or digit, then letters, digits, `.` and `_`, at most `MAX_STOCK_SYMBOL`, 12;
  `stock_symbol` reads one) and optional `name`, `url` (`http(s)`: the card links to it),
  `logo` (a `FeedImage`) and `quotes`, the name of the `StockResolver` that tells what the
  asset trades at. Build it with
  `FeedStock::new(symbol).name(..).url(..).logo(FeedImage::new(..)).quotes("x")`. A stored item
  holds no price, which would be stale as soon as it is stored: the card asks for it when it
  is shown, at `GET /api/v1/stocks/<quotes>/<symbol>`. Register the resolver under that name
  in `SourceRegistry::builtin` (`registry.register_stocks(name, resolver)`). Its
  `quote(symbol)` answers `Quoted::Quote(StockQuote)` (all optional: `price`, `currency` as an
  ISO 4217 code, `change_percent` over the day, `points`, the day's prices oldest first and
  evenly apart, which the chart is drawn from, and a `logo` that came with the price and
  stands in for the stock's own), `Quoted::Nothing` (404) or `Quoted::Busy { retry_after }` (a
  rate limit: 503). The symbol comes from a URL anyone on the network can type: the route
  passes on only what `stock_symbol` reads, and a resolver that asks upstream keeps each
  answer for a while and stops asking while upstream limits it, since every card, tab and
  feed asks through it. The route answers `StockQuote::shown()`: prices that are finite and
  above zero, the newest `MAX_STOCK_POINTS` (500). Without `quotes` the card is the asset
  alone. The field is left out of the JSON when absent, so stored items need no migration.
  `GenericItem` shows such a field with no web code and `Post` reads it; your own renderer
  passes `feedStock(payload.stock)` (`kit/stock.ts`, `undefined` without a symbol) to
  `<StockCard stock={...} />`. Give the source's definition `STOCK_CARDS`
  (`kit/stock-option.ts`) among its `options` and show the card only while it is on (see
  "Stock cards" under [Front-end behaviour](#front-end-behaviour-worth-knowing)).
- **The profiles of the people in posts are told by a `ProfileResolver`**
  (`sources/profile.rs`), asked when a reader rests on a name (see "Profile previews" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)). A payload holds none of it: a bio
  and a follower count go stale, and most names are never rested on. Register the resolver in
  `SourceRegistry::builtin` (`registry.register_profiles(name, resolver)`) and name it in the
  source's web definition (`profiles: '<name>'`); every name of a post `Post` shows then has a
  preview. Its `profile(handle)` answers `Profiled::Profile(FeedProfile)` (a `user`, the
  `FeedUser` a post has, and, all optional, a `banner`, a `bio`, which is a `FeedText`, a
  `location`, a `FeedText` too, shown on one line, `joined_at`, `following` and
  `followers`, each count with the link to its page, `following_url` and `followers_url`; build it with
  `FeedProfile::new(user).banner(..).bio(..)`), `Profiled::Nothing` (404: nobody has the handle,
  or upstream does not show them) or `Profiled::Busy { retry_after }` (a rate limit: 503). The
  handle comes from a URL anyone on the network can type: the route passes on only what
  `profile_handle` reads (ASCII letters, digits, `_`, `.` and `-`, at most `MAX_HANDLE`, 64;
  the same number in `kit/profile.ts`), and a resolver checks it against its upstream's own
  rule, keeps each answer for a while and stops asking while upstream limits it. An
  `@mention` in a text has a preview when it is a span whose text is `@handle` alone and whose
  `link` ends in that handle (`mentionOf`, `kit/rich-text.ts`), so give a mention a span of its
  own, linked to the profile's page.
- **The posts that replies are to are told by a `PostResolver`** (`sources/parent.rs`), asked when
  a reader rests on a "Replying to" line (see "Parent post previews" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)). A payload holds only the parent's
  link (`FeedReply.url`), which the card asks by. Register the resolver in
  `SourceRegistry::builtin` (`registry.register_posts(name, resolver)`) and name it in the
  source's web definition (`posts: '<name>'`). Its `external_id(url)` reads the post's
  `external_id` out of the link, or `None` for a link that is not one of its posts', which is
  then a 404: the link comes from a URL anyone on the network can type, so it is parsed and
  never fetched. The route looks for an item of that id and link (`url` in its payload) among
  the user's own feeds first (`db::items::by_url`) and reads its payload as a `FeedPost`
  (`FeedPost::stored`: an `author`, `body`, `translation`, `media`, `poll` and `url`, under the
  names `Post` reads, and the item's `published_at`), so a source whose payload names them so
  tells its stored posts for nothing. Only else, or where the resolver's
  `stands(payload)` says the stored one lacks something upstream would tell (it is told anyway
  when upstream tells none), is `post(url)` asked, which answers
  `Posted::Post(Box<FeedPost>)`, `Posted::Nothing` (404: deleted, or not shown) or
  `Posted::Busy { retry_after }` (a rate limit: 503); a resolver that asks upstream keeps each
  answer for a while.
- **Links to the post and its author are optional.** Put the post's page in a `url` field
  (`http(s)`) and the author's profile in the author's `url` (`FeedUser.url`, or a field of the
  same name in your own author type). The web app drops anything but `http(s)`. With a post
  link, a click anywhere on the post outside its links and controls opens it in a new tab
  (as does a middle click), and the timestamp becomes a link to it (the keyboard's way there);
  with a profile link, the name and handle open the profile in a new tab. Without them nothing
  is a link. An author's avatar picture (not the initials) opens in the media viewer. `GenericItem` links the post from a `url`, `link` or `href` field;
  your own renderer passes `httpUrl(payload.url)` (`kit/link.ts`) to `{@attach postLink(...)}`
  on its root (with `cursor-pointer`; the feed row has its own hover background) and to `<Timestamp href>`,
  wraps the name and handle in `kit/ProfileLink.svelte` (with the author as `person`, for a
  profile preview) and shows the avatar with
  `kit/ViewableAvatar.svelte`. A quoted post's card opens its `url` the same way, and its
  author's name and handle their profile.
- Add tests: unit-test parsing and mapping, and, if useful, a supervised run against a fake
  HTTP server.

### 2. Generate the payload type

Run `cargo test` (or `cargo test export_bindings`) in `server/`. That writes
`web/src/lib/api/bindings/<Payload>.ts`. Commit the generated file.

### 3. Web: item renderer (optional but expected)

Without a renderer, items show up through `GenericItem`, which guesses a title, text and link.
To add one, create `web/src/lib/sources/<id>/index.ts`. It is discovered automatically, with no
registration step:

```ts
import Newspaper from '@lucide/svelte/icons/newspaper';

import type { HackerNewsStory } from '#lib/api/bindings/HackerNewsStory.ts';
import { defineSource } from '../types';
import StoryItem from './StoryItem.svelte';

export default defineSource<HackerNewsStory>({
	id: 'hackernews',
	icon: Newspaper,
	item: StoryItem,
	rowHeight: 72
});
```

`StoryItem.svelte` receives `SourceItemProps<HackerNewsStory>`, which is
`{ item, payload, feed, options, thread, count }`: the item, its payload, the feed it is shown
from (its `source`, `config` and `match_terms`), the source's options as the widget has them
and, only for a source whose definition says `threads` or `groups`, the item's place in a
thread or a group and how many the group has (see below).

A definition's `options` are switches the source gives every widget showing it
(`SourceOption`: a `key`, a `label`, optional `help` and a `default`), for how a widget shows
the items, which is not the feed's business: widgets sharing a feed each keep their own. The
widget's settings show them under "Display", and each value is kept in the widget's
`settings` under its key (so a key must not be one a widget type uses: `notify`, `limit`);
`sourceOptions` (`sources/options.ts`) reads them with their defaults, and the renderer gets
them as `options`. `x_search` has `highlight_matches`; it, `x_home` and the demo have
`stock_cards` (`STOCK_CARDS`, `kit/stock-option.ts`, on by default).

A definition's `profiles` names the resolver that tells the profiles of the people in its
posts (`x` for `x_search` and `x_home`, `github` for `github_activity`, `demo` for the demo).
It is no option: names have a preview in every feed widget showing such a source, and in none
without it. Its `posts` names the resolver that tells the posts its items reply to, likewise
(`x_search`, `x_home` and the demo).

A definition's `linkTo` says what an item's link is to ("repository"), for a source whose items
are not posts: the feed's context menu names its link entry by it and offers no text to copy
(see "Context menu" under [Front-end behaviour](#front-end-behaviour-worth-knowing)).

A source whose items are posts needs no layout of its own. When its payload has an `author`
(a `FeedUser`, or a type of its own with those fields) and the kit's types under their usual
names (`url`, `edit_history`, `deleted`, `repost`, `reply`, `body`, `translation`, `media`, `tagged`, `disclosures`, `poll`, `stock`,
`link_preview`, `quote`, `note`; all but the author optional), its renderer is `<Post {item} post={payload} {metrics} />`
(`kit/Post.svelte`), as `demo/DemoItem.svelte` and `x/XItem.svelte` are. `Post` reads every
field with its part of the kit (`shownPost` in `kit/post.ts`, which drops what is malformed or
unsafe) and lays the post out: the context lines, the author line, the text, gallery,
the people tagged in it, disclosures, poll, stock card, link preview and quoted post, the metrics, the note. `metrics` lists the counts
below it, in order (`PostMetric`: an `icon`, a `value`, a `label` in the plural with its
`singular`, which a count of one is named by, "1 reply", for one that gives way where
the post is narrow, `drop`, and for one its source gave an animation, `animation`). `stocks={options.stock_cards}` has the post leave its
stock card out where the widget turned them off. What "Rules for source authors" says a renderer of your own passes to
each part, `Post` does.

A definition with `threads: true` (the demo, `x_search` and `x_home`) has the feed merge its
threads: posts one author wrote one after another, each a reply to the last, shown in the
order they are read, as one post (see "Threads" under
[Front-end behaviour](#front-end-behaviour-worth-knowing)). The feed does its part (the
order, no rule between a thread's rows) and gives each of those rows its `thread`
(`ThreadPlace`, `kit/thread.ts`: `start`, `middle` or `end`), which the renderer must lay
the post out by; `{thread}` passed on to `Post` does. Say `threads` only for such a
renderer: one that ignores `thread` would show whole posts with no rule between them.
`GenericItem`, which shows no author, has none merged.

A definition's `groups` says which items next to each other in a feed show under one header
(`Together`, `kit/group.ts`: a function of a newer and an older item), as `github_activity`'s
one person's stars and follows do (`doneTogether`). `groupOrder` finds them. Unlike a thread, a group stays
newest first: its newest item is its `start`, whose renderer is told the `count` for the header,
and the renderer of a `middle` or an `end` leaves the header out. Each stays an item and a row
of its own, so the context menu, the notifications and the counting of new items are each
item's. A source has `threads` or `groups`, not both.

A renderer with another layout reuses `sources/kit/` itself (`Avatar`, `ViewableAvatar`, `Timestamp`, `Metric`, `RichText`, `PostText`, `TranslateButton`, `Gallery`, `TaggedPeople`, `Disclosures`, `Note`, `PostContext`, `QuotedPost`, `LinkPreview`, `PollResults`, `StockCard`, `ProfileLink`, `UserBadges`, `postLink`) and follows
`kit/Post.svelte` for tokens. For pictures and videos, pass
`galleryMedia(payload.media)` (`kit/gallery.ts`, which drops entries that are malformed or
have an unsafe URL) to `<Gallery media={...} />`, with the post's `httpUrl` as `postUrl` (the
viewer's Copy link). The `id` must equal the Rust `SourceMeta.id`. Give the definition a
`rowHeight`, the height in pixels of the shortest item the renderer shows (one line of text):
the server renders as many rows as fill the widget at that height, so too large a value leaves
the widget's end empty until the page runs, and too small a one (the default, 64) renders rows
nobody sees. A source showing posts with `kit/Post.svelte` uses `POST_ROW_HEIGHT`
(`kit/row.ts`).

## List sources

A list source keeps a list up to date, such as trends, instead of emitting items that pile
up: every push replaces the list whole, in the order given. List widgets show it, and only
list sources are offered for them. Use `demo_list` as the reference
(`server/src/sources/demo_list.rs`: made-up trends of topics, the demo authors and the demo
articles, each article saying how long ago it was published, reshuffled every few seconds);
`x_trends` (see [X sources](#x-sources)) is a real
one.

1. In its `SourceMeta`, set `output: SourceOutput::List` (feed sources say `Feed`).
2. In `run`, build `ListItem`s (`sources/list.rs`) and call `ctx.set_list(items)` whenever
   the list may have changed. Each item has an `id` (stable for the same upstream thing and
   unique in the list, so a row keeps its identity while the list is reordered) and, all
   optional, `media` (a round `ListAvatar`: a `name` for its initials, a picture `src` and a
   `hue`; or a square `ListImage`: `src`, `alt`), a `title` (one line), a `title_icon` (a `FeedIcon`, as a
   `FeedSpan` has one, after the title), a `url` (`http(s)`: the
   title links to it, in a new tab), a `description` (two lines; a `FeedText`: plain text,
   or spans whose links open in a new tab, as `x_trends` links related topics, and whose
   `time` tells a date when pointed at, as `x_trends` gives a story's age) and `actions`
   (links shown as buttons, at most `MAX_LIST_ACTIONS`, 3). Build them
   with `ListItem::new(id).title(..).url(..).description(..).avatar(ListAvatar::new(name).src(..).hue(..))`
   (or `.image(ListImage::new(src).alt(..))`) `.action(label, url)`. Picture URLs are
   `http(s)`, image `data:` URLs or server paths; action URLs `http(s)`. A square picture
   opens in the media viewer when clicked, so give the original (see "Media is the original"
   under [Recipe: add a data source](#recipe-add-a-data-source)). `set_list` keeps the
   first `MAX_LIST_ITEMS` (100), drops repeated ids and extra actions, stores the list only
   when it differs from the stored one (then it pushes it and returns `true`) and sets the
   status to `ok`.
3. Give it a `web/src/lib/sources/<id>/index.ts` for its icon:
   `defineSource({ id, icon })`. It needs no item renderer: the List widget renders
   `ListItem`s.

`GET /feeds/{id}/list` returns the stored list (`FeedList {items, updated_at}`, empty with
`updated_at: null` before the first push); the web app's `ListStore`
(`feeds/list.svelte.ts`) loads it when it subscribes, reconnects or gets `resync`, and takes
each pushed `list` whole (an older one, by `updated_at`, never replaces a newer one).

## X sources

`server/src/sources/x/` reads X (Twitter). Overlord builds no X request itself: every one is
made by [twscrape](https://github.com/vladkens/twscrape) in the embedded Python.

```
x_search ─┐
x_home   ─┤
x_trends ─┴▶ XApi ─▶ TwscrapeApi ─▶ PyRuntime ─▶ bridge.py ─▶ twscrape ─▶ X
 (Sources)  (trait;   (init once)    JSON string in, JSON string out
             faked in tests)
```

- **`PyRuntime`** (`src/python.rs`, not specific to X) starts CPython on first use
  (`PyRuntime::global`), adds the `OVERLORD_PYTHON_PATH` folders and runs one asyncio event
  loop on a thread of its own (`python-asyncio`; a selector loop on Windows, which curl_cffi
  needs). `load` compiles a module from source held in the binary; `call(module, function,
  argument, timeout)` awaits `async def function(argument: str) -> str` on that loop from
  `spawn_blocking`, so no Python runs on a tokio worker. A Python exception becomes an error
  reading `Type: message`; on a timeout the coroutine is cancelled, and so it is when the
  call's future is dropped (its feed was stopped or changed, the server is stopping): it would
  otherwise run on for nobody, and tokio waits for the thread waiting on it before the process
  exits.
- **`bridge.py`** (compiled in with `include_str!`) is the only code that touches twscrape,
  and it maps nothing: `init({db, cookies})` creates the `API` and stores the account;
  `search({query, product, max_pages, since_id})` reads `search_raw` page by page and returns
  `{"status": "ok", "tweets": [...]}` (`Tweet.dict()` of each; the request is `search_raw`'s
  made through twscrape's `_gql_items` with `withArticleRichContentState` on, so an X Article
  comes with its formatted text), `{"status": "rate_limited",
  "retry_after": seconds}` (from the account's lock on the search queue) or `{"status":
  "unauthorized", "message": ...}` (twscrape deactivated the account: an expired or rejected
  session). It stops after the page that reaches `since_id`, after a page with nothing new, or
  at `max_pages`. `home({timeline, max_pages, since_id})` reads the account's home timeline the
  same way and returns the same: twscrape has no operation for it, so the bridge holds the ids
  of X's own, taken from X's web client (`bundle.HomeTimeline`; refresh them by hand if X
  retires them): `HomeLatestTimeline` for `following` (the Following tab, newest first) and
  `popular` (the same with `enableRanking`, X's "Popular" sort), `HomeTimeline` for `for_you`.
  Both ask for no ads, but X sends some anyway; `_promoted_ids` finds them on each page (entries
  with `promotedMetadata`) and every read leaves them out, so an old ad neither shows nor stops
  the reading at `since_id`. Its rate limit comes from the lock on the operation's own queue. X's search results name the person a post replies to without a profile
  picture, so `"users"` adds the profiles (`User.dict()`, by user id) of those it knows: the
  authors of posts read (kept in memory for a day, up to 5000), else asked of X with
  `user_by_id`, at most 20 a search (the next poll goes on), stopping at the first failure
  (X's limit on that queue); an account X does not show is not asked for again that day.
  `read_search_reply` hands each profile to the post's `inReplyToUser`, and the "Replying
  to" line shows its avatar. X also sends the post a post quotes, but of the post that one
  quotes in turn only the id (`quotedRefResult`; X's own client gets it with another query),
  so twscrape leaves it out unless the page holds that post anyway. `"quotes"` adds those
  posts (`Tweet.dict()` without what they quote or repost, by post id; `_nested_quotes`): a
  post read on this poll's pages, else one asked of X with `tweet_details_raw` (the `TweetDetail`
  queue), at most 10 a search (`MAX_QUOTE_LOOKUPS`; the next poll goes on) and kept in memory
  for a day (up to 2000), so a post a later poll meets again costs no request. X's limit on
  that queue stops the lookups, not the search; a post X does not show, or twscrape cannot
  read, is not asked for again that day. `read_search_reply` hands each to the quoted post
  that names it (`Tweet::attach_nested_quotes`). twscrape's `PollCard` keeps a poll's labels
  and counts and drops the rest of X's card, so `"polls"` adds, by post id, what Overlord shows
  of that (`_poll`, of each card `_cards` reads off a page as X sent it, at no request): `images`, each choice's
  picture as X gives it (`choiceN_image_original`'s `image_value`: `url`, `width`, `height`;
  null for a choice without one), in the order of twscrape's options, when a choice has one,
  and `ends_at`, when voting closes or closed (the card's `end_datetime_utc`).
  `read_search_reply` hands them to the poll of the post, or of the post it reposts
  (`Tweet::attach_poll_extras`); an end it cannot read is none. twscrape keeps a broadcast's
  card as a title and a link, and a Space's as nothing, so `"broadcasts"` adds, by post id,
  what the post's card is for (`_plays`, of the `broadcast`, `periscope_broadcast` and
  `audiospace` cards): its `kind` (`broadcast` or `space`), its `id`, the `card`'s values as X
  gives them (the title, the broadcaster's names and id, the state, the media key, the size,
  the thumbnails), and what X tells beyond the card (`_playing`): `info` (state, title, start
  and end, how many watch and watched, whether there is a replay, the media key) and `user`,
  whose it is. A poll's broadcasts are asked about in one request
  (`1.1/broadcasts/show.json`, the ids as a repeated parameter, through twscrape's
  `QueueClient`, queue `BroadcastShow`; `_show`), and their broadcasters join the profile
  lookups above. A Space takes a request each (`_space`: X's older `AudioSpaceById`, whose id
  the bridge holds, as the home timeline's; the newer one gives no media key), which also
  names its host: at most 10 a read (`MAX_SPACE_LOOKUPS`), the newest post's first, so the
  top of the feed is whole when it shows (the feed asks about the rest afterwards, from
  there down: the watch, under `x_search`), kept in memory for a minute while
  it has not ended and for a day once it has. X's limit on either queue leaves `info` out and
  fails nothing. `read_search_reply` hands each to the post its card is on
  (`Tweet::attach_playing`, as `Tweet.playing`: a `Playing`). X sends its own translation of
  a post's text with the post (`grok_translated_post_with_availability`, beside its
  `rest_id`), which twscrape asks for (its `GQL_FEATURES` turn
  `responsive_web_grok_show_grok_translated_post` on, and its `x-twitter-client-language`,
  `en`, is the language translated into) and then drops. `"translations"` adds, by post id,
  what X sent (`_translations`, read off each page as X sent it, at no request): of every
  post whose `is_available` is true, a reposted or quoted one too, the `translation`, the
  `source_language`, the `destination_language` and the `entities` of its `data`, as X gives
  them. X sends one only where it has made it already: of popular posts, mostly, and of few new
  ones. `"untranslated"` tells the others, by post id with their language (`_untranslated`: X
  marks a post in another language than it is read in `is_translatable`), and `translate`
  asks X for theirs, as X's own client does as it shows a post (`2/grok/translation.json`,
  which streams its answer; `_read_translation`). The maker decided so on 2026-12-25, for
  feeds and previews alike. `translate({posts, reserve})` makes at most 10 requests a call
  (`MAX_TRANSLATIONS`), all at once and 40 s each at most (a long post takes X over 20), while more than `reserve` are left of X's limit (100
  in 15 minutes), and returns the `translations` and the posts `asked`, which had their turn.
  X sends a translation it was asked for with the post from then on; the bridge remembers for
  an hour what came of asking, so a post X does not translate is not asked about with every
  poll. The requests go past twscrape's `QueueClient.get`, which would take the account out
  of use for a refusal of one post. The post a quoted post quotes is asked for anyway (the
  `"quotes"` above, now through `tweet_details_raw`), and `TweetDetail` translates the post
  asked for: its translation joins `"translations"` and is remembered with the post.
  `read_search_reply` hands each to its post (`Tweet::attach_translations`, as
  `Tweet.translation`: a `Translation`). X also sends, with a post, the asset each of its
  cashtags names, where it knows one (`legacy.entities.symbols[]`, or a long post's
  `note_tweet` `entity_set.symbols[]` in their place: each with a `tag` whose `rest_id` is the
  ticker and whose `info.info.name` the asset's name), which twscrape drops. `"stocks"` adds
  them, by post id (`_stocks`, read off each page as X sent it, at no request; `_named`: in
  the text's order, each ticker once, at most 4, `MAX_STOCKS`), a reposted or quoted post's
  too. `read_search_reply` hands each list to its post (`Tweet::attach_stocks`, as
  `Tweet.stocks`). X also sends, with every account, the label its own client shows beside
  the account's name (`affiliates_highlighted_label`, beside the user's `rest_id`: `{}` for
  an account without one, else a `label` with a `userLabelType`, a `description`, a `badge`
  whose `url` is a picture, and a `url` whose `url` is the organization's account,
  `https://twitter.com/<handle>`), which twscrape's `User` drops. An account that
  belongs to a verified organization is labelled with it: `BusinessLabel`, the
  organization's name and its profile picture at 73 px (`_bigger`). `"affiliations"` adds
  them, by user id (`_affiliations`, read off each page as X sent it, at no request: the
  `userLabelType`, `description`, `badge` and `url` of each account that has a label), whichever
  post the account wrote. The author of a post asked for (the `"quotes"` above) has theirs
  read off that reply and remembered with the post. `read_search_reply` hands each to the
  authors of its account's posts, a reposted or quoted post's too
  (`Tweet::attach_affiliations`, as `User.affiliation`: an `Affiliation`). X also sends, with a post, what is disclosed about
  it (`content_disclosure`, beside its `rest_id`: `ai_generated_disclosure` with
  `has_ai_generated_media`, set by the author or read by X off the file's C2PA data, and
  `advertising_disclosure` with `is_paid_promotion`), but leaves it empty unless the request
  turns on two features twscrape's do not (`DISCLOSURE_FEATURES`, from X's web client), so
  `init` adds them to twscrape's `GQL_FEATURES`, which go with every operation.
  `"disclosures"` adds what it holds, by post id (`_disclosures`, read off each page as X sent
  it, at no request), a reposted or quoted post's too; that of a post asked for (the
  `"quotes"` above) is read off its reply and remembered with it. `read_search_reply` hands
  each to its post (`Tweet::attach_disclosures`, as `Tweet.disclosure`). X also sends, with each
  picture and video of a post, the accounts tagged in it (`features.all.tags` of each of
  `legacy.extended_entities.media`: a `type`, `user`, a `user_id`, a `name` and a
  `screen_name`, and no profile), which twscrape's `Media` drops. `"tagged"` adds the `name`
  and `screen_name` of each, by post id (`_tagged`, read off each page as X sent it, at no
  request; `_people`: once each, however many of the post's pictures they are in), a reposted
  or quoted post's too, and that of a post asked for as its disclosures are.
  `read_search_reply` hands each list to its post (`Tweet::attach_tagged`, as
  `Tweet.tagged`). The profiles
  asked for with `user_by_id` (the "Replying to" lines, a broadcaster) come without one; one
  read off a page is kept with its label (`_labelled`).
  `states({broadcasts, spaces})`
  asks the same two questions for ids alone (the Spaces in the order given, at most 10) and
  returns `{"status": "ok", "broadcasts": {id: info}, "spaces": {id: info}, "hosts": {id:
  user}}`, leaving out what X did not tell: how the broadcasts of stored posts stand now, and
  whose each Space is. `stream({media_key})` returns `{"status": "ok", "url": ...}`: where
  the media plays from now (`1.1/live_video_stream/status/<key>`, queue `LiveVideoStream`:
  the HLS playlist, a live one's or its replay's), null when X has none (it answers 404 for
  one not started, which twscrape tries three times before giving up, so nothing asks for
  those), or `rate_limited` and `unauthorized`. The key must be digits and `_`.
  `stock({symbol})` returns `{"status": "ok", "stock": ...}`: what X's own client shows in a
  cashtag's card, asked with its query (`smartTagAttachmentCardQuery`, whose id the bridge
  holds, taken from X's web client as the home timeline's are; refresh it by hand if X
  retires it) through twscrape's `_gql_item`, for the day in 5-minute steps (`timeframe`
  `1D`, `candleSize` `5m`: 124 to 288 prices when measured on 2026-12-22). `stock` is X's
  `quote` (the price as `units` and `nanos` with its `currency_code`, and
  `change_24h_percent`), its `logo_url` and the chart's `points` (each a `timestamp` and a
  `price`), as X gives them; null for a symbol X knows no asset by (X answers that with
  nothing, not with an error, so nothing locks). Or `rate_limited` and `unauthorized`. The
  symbol must be one (letters, digits, `.` and `_`, 12 at most). `profile({handle})` returns
  `{"status": "ok", "profile": ...}`: the account with that handle (`User.dict()`, with its
  label as `affiliation` where it has one), null when X shows none. It asks
  `user_by_login_raw` (the `UserByScreenName` queue, which nothing else uses), one request,
  unless the account is among the profiles kept in memory for a day, and keeps what it learns
  there; or `rate_limited` and `unauthorized`. The handle must be one (letters, digits and
  `_`, 15 at most). `known_profile({handle})` looks among those kept alone: it asks X nothing
  and does not wait for the lock. `post({id})` returns the post
  with that id in a reply like `search`'s: `"tweets"` holds it alone, or nothing when X shows
  none, beside its `"translations"`, its author's `"affiliations"` and its `"polls"`. It is looked up as the posts that quoted posts quote are (`_look_up`, `TweetDetail`) and shares their memory of a day, but one
  not to be had is asked for again, and so is a translation X can make and did not send; or `rate_limited` and `unauthorized`. The id must be digits. `hashflags({})` returns
  `{"hashflags": [...]}`: X's list of the hashtags that have a picture now, each with its
  `asset_url` and when its campaign starts and ends, as X gives them (`1.1/hashflags.json`, one
  request, about 500 of them in 124 KB when measured on 2026-12-26; X names none in a post). It goes past
  twscrape's `QueueClient.get`, as translations do, so a refusal is an error and never takes the
  account out of use. One lock serializes searches, home timelines, trends and these, since one account serves one request
  at a time. `trends({category, place})` returns `{"status": "ok", "trends": [...]}` in X's
  order, as X gives them (not twscrape's `Trend` model, which drops a story's picture and
  context line): with a `place` (a WOEID), that place's top trends from
  `1.1/trends/place.json`, asked through twscrape's `QueueClient` (queue `TrendsPlace`); else
  one page (the whole list) of the Explore tab `category` through `trends_raw`, its
  `TimelineTrend`s as `twscrape.utils.to_old_rep` finds them (`for_you`, which twscrape does
  not name, is the timeline id `FOR_YOU`, encoded like the others). Or `rate_limited` (from
  the lock on the queue used, `GenericTimelineById` or `TrendsPlace`) and `unauthorized`, as
  for searches. Every `ok` reply also has `"budget"`: X's rate limit on the queue asked,
  `{limit, remaining, reset}`, as the `x-rate-limit-*` headers of the queue's last response
  told it (null until one has). `init` wraps twscrape's `QueueClient.get`, which all of its
  requests go through, to note them (`_watch_budgets`, `_note_budget`): the pages a read
  yields would not do, since twscrape passes on no response without posts (a search that
  finds nothing costs two or three requests that way) and drops the one that says nothing is
  left. It turns twscrape's telemetry off (`TWS_TELEMETRY=0`).
- **The account** is the session in `X_COOKIES`. twscrape wants a SQLite file for it (and
  keeps the account's rate limits there): `<temp dir>/overlord-x/accounts.db`, rebuilt from
  `X_COOKIES` at every start, so a lock left by a killed process does not outlive it. The
  cookies sit in that file in plain text, so its folder is never one that was there already,
  which on a shared machine anyone may have made: `prepare_dir` deletes `overlord-x` with what
  is in it and creates it anew (`0700` on Unix), and the X sources fail where it cannot (a
  folder of another user's in a sticky `/tmp`). Nothing else may be kept in that folder.
- **`XApi`** (`x/mod.rs`) is the seam: `search(&SearchRequest) -> SearchOutcome` (`Tweets` or
  `RateLimited`), `home(&HomeRequest) -> SearchOutcome` and `trends(&TrendsRequest) -> TrendsOutcome` (`Trends` or `RateLimited`),
  `translate(&TranslateRequest) -> Translations` (the translations of posts X sent none with, and which posts had
  their turn), and for broadcasts `states(&StatesRequest) -> States` (how the broadcasts and Spaces named
  stand now, by id, and each Space's host; none for what X did not tell) and `stream(media_key) -> StreamOutcome`
  (`Stream(url)`, `Missing` or `RateLimited`; `TwscrapeApi` keeps each answer for a minute,
  `STREAM_KEPT`, since one play asks more than once, and gives no address that is not `https`),
  and for stock cards `stock(symbol) -> StockOutcome` (`Quote(StockQuote)`, `Missing` or
  `RateLimited`; see "Stock cards" below),
  and for profile previews `profile(handle) -> ProfileOutcome` (`Profile(FeedProfile)`, `Missing` or
  `RateLimited`; see "Profile previews" below),
  and for deleted posts `standing(ids) -> HashMap<String, bool>` (whether X still has each; see
  "Deleted posts" below),
  and for parent post previews `post(id) -> PostOutcome` (`Post(Box<FeedPost>)`, `Missing` or
  `RateLimited`; see "Parent posts" below).
  `TwscrapeApi` is the real one, created once in `SourceRegistry::builtin` and
  shared by every X source; `tests/x.rs` runs the source against a fake, with no Python.
  Its calls take turns (`turn`, a tokio mutex held for each call into `bridge.py`), in the
  order they were made: a request waiting for another uses no thread and none of its timeout
  (`SEARCH_TIMEOUT` and the like time one request, not the queue before it). `pacer()` is its
  `Pacer`, which an implementation tells what X says of its rate limits: the budget of a
  reply (`Pacer::report`), and a rate limit met (`Pacer::exhausted`).
- **Auto** (`x/pace.rs`): an `interval_seconds` of 0 (`AUTO`, the default of every X source
  and the first position of its slider, "Auto") refreshes the feed as often as X's rate limit
  allows. X counts requests per account and operation (twscrape's queue: `Queue` is
  `Search`, `HomeLatest` for Following however sorted, `HomeForYou`, `Trends` and
  `PlaceTrends`) in windows of 15 minutes. The `Pacer` keeps each queue's latest `Budget`
  (`limit`, `remaining`, `reset_at`) and counts the feeds on auto that poll it: each holds a
  `Seat` (`Pacer::join`) for as long as its `run` lives, so a feed nobody watches leaves its
  share to the others. `Seat::wait` is the time to the reset × seats ÷ (remaining − reserve):
  the feeds of a queue poll as often as each other and spend what is left by the reset. The
  reserve is a fifth of the limit, at least 2, for whatever else draws on the account (the X
  apps it is signed in to, feeds on an interval, a poll that reads several pages; a poll is
  counted as one request, and what it cost more shows in the next budget), and because
  twscrape drops the response that reports nothing left. With nothing to spend a seat waits
  for the reset; a window that ended counts as whole (for 15 minutes); no wait is under
  `FLOOR` (15 s); and while X has told no budget, it is the source's `FALLBACK` (120 s,
  trends 300 s). On top of each wait, and alone before a feed's first poll, comes a random
  1–5 s (`JITTER`; none from `Pacer::default()`, which tests use), so that a feed on auto
  does not ask at a machine's pace. Feeds on an interval are not paced and wait for nothing.
  `Schedule` is what a source's loop ticks on: a `Ticker`, or a seat and `ctx.sleep`, which
  tells clients the next refresh.
- **`x_search`** (`x/search.rs`): `sort` (`latest` or `top`) and `interval_seconds` (a
  slider: Auto, the default, then 30 to 3600 in steps of 30), then a query builder (`x/query.rs`). The
  builder's fields are grouped (Words, Accounts, Post type, Media and links, Engagement, Date
  and place), most of them one operator of X's search
  ([the list](https://github.com/igorbrigadir/twitter-advanced-search)): text fields for
  terms (words, a phrase, hashtags, accounts, a list, a linked site, a time span, a place),
  dates, selects for choices (language, replies, reposts, quotes, media, links, account type,
  interactions), switches and minimum and maximum counts (one line each for replies, likes and
  reposts; both inclusive, so a maximum of 499 is sent as `-min_faves:500`; each maximum is
  `.at_least` its minimum). "All of these words" (`all_words`,
  shown with `AND` between its terms) and "Any of these words" (`any_words`, with `OR`) are
  `terms` fields, edited as chips, as are "Any of these hashtags" (`hashtags`: `OR`, each
  term prefixed with `#`) and the three "any of these accounts" fields (`from_accounts`,
  `to_accounts`, `mentioning`: `OR`, each term prefixed with `@`). "All of these words" is passed on as typed (its terms joined
  by spaces, X's implicit AND), so it holds anything the others cannot (any operator, brackets,
  `OR`): every search can be shown in the builder. `QueryConfig::compose` turns the fields
  into the search string, in field order: lists of terms become `(a OR b)` or `-a -b`,
  handles lose their `@`, a choice left at its default adds nothing. `query::parse` reads a
  search back into the fields (`apply_text`): `OR` binds its neighbours into a group and
  brackets are read through (`MAX_NESTING`, 8, levels deep: reading a group recurses, so one
  nested deeper is a term as typed); each term goes to the field that makes it, and a term no
  other
  field takes, or an earlier one for a field that takes one value, stays in `all_words`, as
  typed and in its place, so a search reads back to the same fields. A term typed again (in
  any case) is read once: an alternative of an `OR` group (one left alone is a term like any
  other), a word that repeats an earlier word or the term a field was set from (`rust rust`,
  `#a #a`, `lang:en rust lang:en`), and what the search excludes. A bare `OR` or `AND` kept as
  typed is no term, and a term that means something else where it stands again is no repeat
  (`rust (rust OR tokio)`). So the search's own text cannot put a chip in a list twice. `build` refuses an
  empty search, a field it cannot read and a search over `MAX_QUERY` (500) characters;
  `Source::budget` reports the length, so the form shows it. `QueryConfig::match_terms`
  (the source's `match_terms`) lists what the search finds posts by, read from the search
  `compose` makes: its words, phrases (unquoted), `#hashtags`, `@mentions` and `$cashtags`,
  through every group, without `OR`, operators (`from:`, `filter:`, `lang:`) and what it
  excludes (`-word`); a widget marks them in its posts when its "Highlight matching text" is
  on. To add a filter, add its field
  to `fields()`, its member to `QueryConfig`, its operator to `compose` and its reading to
  `Parsed` in `parse`. It is polled by `timeline::poll` (`x/timeline.rs`), which `x_home`
  shares: the source says how its posts come (`Order::Newest` for `latest`, `Order::Ranked`
  for `top`) and makes the request for the `Reach` (`max_pages`, `since_id`) each poll is
  given; the rest is the poll's. Its saved state
  is `since_id`, the newest post seen. The first poll reads up to 3 pages (about 60 posts) so
  a new widget starts full; later polls read back to `since_id`, at most 5 pages, and usually
  one. So does the poll that a watcher's return starts (see "Sources run on the server" under
  [Architecture](#architecture)): a feed nobody watched for long has a hole in its history,
  between the posts it had and the 5 pages (about 100 posts) read back. `top` has no order of time, so it reads one page each time. Posts that come back are
  re-emitted, which updates their counts in place. A rate limit is not a failure: the source
  stalls the feed (`ctx.stall`: status `warning`, "Encountered a rate-limit from X.", with the
  time it resets as `due_at`), keeps the posts and keeps ticking (twscrape asks X nothing while the
  limit lasts). Anything else (`X_COOKIES` missing, a rejected session, twscrape not
  installed, the network) fails the task, which the supervisor shows and restarts with
  backoff. Once a poll's posts are stored, the feed asks for the translations X did not send
  (`Untold` in `x/timeline.rs`; a quoted post's too): 10 at a time from the top of the feed
  down, other feeds taking their turn between, each round emitting its posts again with
  theirs (`post::translate_stored` changes nothing else of the stored post). It leaves 20
  requests of X's limit for previews (`TRANSLATIONS_KEPT_BACK`); up to 100 posts past it wait
  for a later poll, for as long as the feed runs. It asks only while a dashboard with a widget on the feed translates posts
  (`FeedContext::is_translated`); until then the posts wait likewise. A stored post still to
  be asked about says so (`XPost.untranslated`, its language).
  A stored post must not say "Live" after the end, and later polls do not read it
  again, so the poll keeps a watch (`Watch` in `x/timeline.rs`, saved in the feed's state as
  `watching`): the posts read whose broadcast or Space has not ended, or whose Space X has
  not told of yet (`post::unfinished`, `Playing::untold`), at
  most 100 (`MAX_WATCHED`), each for a day (`WATCHED_FOR`). With each poll it asks how they
  stand (`XApi::states`: every broadcast in one request, and the 3 Spaces asked longest ago,
  `SPACES_A_POLL`, one request each) and, for one whose state changed, reads the stored post
  back (`ctx.item`), puts the broadcast as it is now in its place (`post::replace_playing`)
  and emits it again. One that has ended is let go; one let go while live is emitted without
  its state, so it says nothing that will not stay true. A read asks about the Spaces of its
  10 newest posts only, so a post further down is stored with the link to its Space and
  nothing else. Once the poll's posts are emitted, the watch asks about those Spaces
  (`Watch::untold`): 10 at a time (`SPACES_A_ROUND`), the newest post's first, so what shows
  at the top of the widget fills in first and what is far down it last, for up to 10 rounds
  a poll (`FILL_ROUNDS`; a round X tells nothing in ends them, and other feeds take their
  turn between rounds). A post X then tells of is emitted with the Space where a read would
  have put it (its quote, or the quoted post's), its link out of the text
  (`replace_playing` with `missing`). One asked about without an answer waits behind those
  not asked yet, and is given up after an hour (`UNTOLD_FOR`).
- **`x_home`** (`x/home.rs`, "X Home"): the home timeline of the account in `X_COOKIES`. A
  `timeline` select (`following`, "Following - Latest", the default; `popular`, "Following -
  Popular"; `for_you`, "For You") and `interval_seconds` (as `x_search`'s:
  `timeline::interval_field`). It is polled by the same `timeline::poll`: Following as
  `x_search`'s `latest` (3 pages at first, then back to its saved `since_id`); the two ranked
  timelines have no order of time and read one page each time, as `top` does. Rate limits
  and failures are handled alike. The web half is `sources/x_home/index.ts`.
- **`x_trends`** (`x/trends.rs`) is a list source ("X Trending", for List widgets): a
  `category` (the Explore page's tabs as the account sees them: For you, tailored to it;
  Trending, which follows its Explore settings on X, location and personalized trends; News,
  Sports, Entertainment; default Trending), a `location` (default `account`, labelled "For You": the Trending tab;
  else a place's WOEID, for its top trends, tailored to nobody; only with Trending, which
  `validate` checks) and `interval_seconds` (a slider: Auto, the default, then 60 to 3600 in
  steps of 60; its loop ticks on a `Schedule` too). The places are `x/places.rs`, a snapshot of X's `1.1/trends/available.json` (466
  WOEIDs: Worldwide, then countries and towns by label); refresh it by hand if X adds some.
  Each poll is one request, and `set_list` replaces the list. `Trend` mirrors X's objects
  leniently. Topics (`rank`, `trend_metadata`'s `domain_context` and `meta_description`,
  `grouped_trends`) become rows titled "1. Name", described "Sports · Trending · 43.3K posts ·
  Trending with A, B" (at most 3 related topics, each a link to its search: the description is
  spans); a place's trends (`tweet_volume`, ranked in the order X gives them) are described
  "11K posts". Their titles link to `x.com/search?q=<name>` (id `trend:<name>`). Stories (no
  rank; `social_context.text`, "16 hours ago · News · 78K posts"; `thumbnail_image`; a
  `twitter://trending/<id>` link) become rows with the picture (the original,
  `image::original`) and a title linking to `x.com/i/trending/<id>` (id `story:<id>`). X tells
  a story's age in those words alone, so the age its line starts with (a part ending in
  "ago"; "Trending now" is none) is a span whose `time` is when X made the story, read from
  its id (`story_time`: X's ids are the milliseconds since 4 November 2010, then 22 bits that
  tell no time; none for an id that reads as a time yet to come, or as one over a year ago).
  That is an estimate of the moment X's words count from, which the maker took as close
  enough (2026-12-22): of 14 stories measured that day, each id's time was within the hour
  (or the day) of the age X stated, its hours 0.2 to 0.6 more than the id's. A topic and a
  place's trend state no age. No row has buttons. Ranked rows
  are sorted by rank; the rest keep X's order. A rate limit is handled as by `x_search`: the
  list stays. The web half is only `sources/x_trends/index.ts` (its icon).
- **`XPost`** (`x/post.rs`) is the payload of every X source, built from the kit's types: an
  `author` (`FeedUser`: name, handle, the avatar as the account uploaded it, profile link and
  badges, which are a blue check for X Premium, an amber one for an organization, a grey one for a government
  account, after the check the picture of the organization the account belongs to (with its
  handle and link, for its profile preview), and a
  lock for a protected one), `url`, `edit_history` (the page of the post's versions,
  `<url>/history`, on a post that was edited), `repost`, `reply`, `body`, `translation`,
  `media`, `tagged` (the accounts tagged in the media: name, handle and profile link; a repost
  shows the original's, a quoted post its own), `disclosures` ("Made with AI", then "Paid partnership", X's own words; a repost
  shows the original's, a quoted post or article its own), `quote`, `link_preview`, `poll`,
  `stock` and `metrics` (`XMetrics`: replies, reposts,
  quotes, likes, bookmarks, views). A repost is shown as the original post with "Reposted
  by". X makes every edit a post of its own, with its own id and date, and names the first
  version on it (`edit_control`'s `initial_tweet_id`, twscrape's `editControl`): a post that
  names an earlier one was edited (a repost, when its original was). A version read before the
  edit stays in the feed as the item it was. A post X sent its translation with has it in
  `translation` (a `FeedTranslation`: English, with the language X took the post to be in), and so has each quoted post
  (`FeedQuote.translation`), a repost the original's: `translation` in `x/post.rs` reads X's
  text as `text` reads the post's (`x/text.rs`, with the links X names in the translation,
  else the post's own). X translates the text it displays, so the handles a reply starts with
  and the media's link are not in it, while the links to a quoted post, a card or a broadcast
  are, and leave it as they leave the text (when a Space is told of later too:
  `drop_links`). A long post's translation is of its whole text. None is kept for a post
  that shows no text, one that says what the text says, or one into the language X took the
  post to be in; an X Article's text and a poll's choices come untranslated. A post that
  publishes an X Article (a long-form post) shows it in `quote`, as a quote with a title: its
  cover, title and the start of its text (`x/article.rs` maps its Draft.js content state to
  `FeedText` blocks, up to about `MAX_QUOTE_TEXT` characters: paragraphs split at blank lines,
  headings, lists, block quotes, fenced code, bold/italic and links; pictures, dividers and
  embedded posts are left out; without the content state, X's plain `preview_text`), and its
  `x.com/i/article` link leaves the text. The quote links to the post that publishes the
  article, which shows it: X finds nothing at `x.com/<handle>/article/<article id>` (migration
  `0009_x_article_links` rewrote those links in the posts stored before). A quoted post that
  publishes one shows the article.
  A quoted post that quotes a post in turn holds it (`FeedQuote.quote`, mapped the same, an
  article included, and holding none itself): X sends that post's id alone, and the bridge
  finds the post (its `"quotes"`, above). Until it has (more than 10 to ask for in one poll,
  X's limit on `TweetDetail`, a post X does not show), nothing shows in its place; the link to
  it stays out of the quoted post's text either way. `x/tweet.rs`
  holds lenient mirrors of twscrape's models (every field defaults; a card that cannot be
  read is dropped, a post that cannot is skipped with a warning). `x/text.rs` turns a post's
  text into a `FeedText`: `t.co` links become their real target with X's display text;
  `@handles`, `#hashtags` and `$CASHTAGS` link to x.com; an email address, which X leaves as
  text, becomes a `mailto:` link (`email`: not a handle on another network,
  `@ada@example.social`, nor `git@host:path`), in an article's text and a profile's location
  too (posts stored before have none until they are read again); the `t.co` links that stand for the
  post's media, quoted post and card are dropped, as are the handles a reply starts with (the
  "Replying to" line names them); `&amp;`, `&lt;` and `&gt;` are unescaped. A post is a reply
  only when X gives the post it replies to (`inReplyToTweetIdStr`, `parent_id` in `x/post.rs`):
  X also names a user as replied to on a post that merely starts with their `@handle` (a
  quote post, say), which has no "Replying to" line, keeps the handle in its text and costs
  no profile lookup. Every picture is X's original, in a feed as in the media viewer, never a
  smaller size of it. X keeps the pictures of posts and cards and the posters of videos in
  several sizes on `pbs.twimg.com`, and an address that names none (which is what twscrape
  gives) gets `medium`: 1200 px at most on its longer side, encoded again. `original`
  (`x/image.rs`) sets `name=orig` on an address in a folder X keeps sizes of (`media`,
  `ext_tw_video_thumb`, `amplify_video_thumb`, `tweet_video_thumb`, `card_img`), in place of
  any size it names, and leaves every other address alone; `picture` and `clip` in
  `x/post.rs` pass every picture and poster through it, and `x_trends` its stories' pictures.
  A profile picture is not sized by name (X answers 404 to `name=orig` on one): `avatar` drops
  the size from the end of the file's name (`_normal` from X's 48 px address of an account,
  `_bigger` from its 73 px one of the organization an account belongs to; `AVATAR_SIZES` has
  the others), which leaves the picture the account uploaded,
  whatever its size (often 400 px, sometimes less). An organization's badge is that picture
  too, of its own account (`organization` in `x/post.rs`): 33 KB where the 73 px one is 3 KB,
  for the one measured on 2026-12-22, shown 16 px wide. The payload's `width` and `height` were
  the original's already. Originals run to 4096 px and 3 MB: a wall of four X feeds loaded
  56 MB of pictures where `medium` took 16 MB, and decoding them took 4.3 s (off the main
  thread) where it took 1.6 s, when measured on 2026-12-22. Migration
  `0006_x_original_pictures` rewrote the addresses of posts stored before. Videos use the
  MP4 of the highest bitrate X has (its playlists are HLS, played only as a stream); a GIF is
  an MP4 on X, so it is a `FeedVideo` that loops. X marks
  a post, not its pictures, as sensitive (`possibly_sensitive`, the one key of twscrape's
  `Tweet` in snake case), so every picture and video of such a post is `explicit`
  (`post_media` in `x/post.rs`); a quoted post goes by its own mark, a repost by the
  original's. A poll
  whose choices have pictures shows each as its option's `image` (X's original size), and a
  poll says when its voting ends (`ends_at`): twscrape gives neither, the bridge's `"polls"`
  does. A post whose card is for a broadcast or a Space shows it in `quote`, as a quote of
  that `kind` with a title (`post::playing_quote`, of the bridge's `"broadcasts"`), unless the
  post publishes an article or quotes a post; a quoted post's shows inside it, as the post it
  quotes. Its author is the broadcaster or the Space's host (the card's names without a
  profile), its title X's (a Space without one is "<host>'s Space"), its link
  `x.com/i/broadcasts/<id>` or `x.com/i/spaces/<id>`, its date when it started, and the card's
  link leaves the text. Its media is one `FeedVideo` that is a `stream`, with the card's
  largest thumbnail as its poster and the broadcast's size; a Space's is `audio`. Its URL is
  `/api/v1/media/x/<media key>` (`stream::path`), which the `x` media resolver (`XStreams`,
  `x/stream.rs`) answers with where X plays it from now: a live playlist's address stops
  working when the broadcast ends, so none is stored. Live, the video is `live` with how many
  watch; ended, it has its length (end less start) and how many watched. One with nothing to
  play (not started, ended without a replay, no media key) shows the cover as a picture and
  says why in its text: "Scheduled for 22 December 2026, 16:00 UTC.", "Not started." or
  "Ended. No replay." A Space X has told nothing of (not among a read's 10 newest and not
  asked about yet, X's limit, a Space X does not show) and a
  broadcast nobody can be named for show nothing, and the link stays in the text. X retired
  the `periscope_broadcast` card and none was found to test with: it is read as a broadcast,
  by the id in its link. The stream is HLS on `*.video.pscp.tv`, which refuses a request
  that names another site in `Origin` (403) or `Referer` (401): only a `<video>` plays it,
  with the browser's own HLS player (Chromium and Safari), and no script can fetch it or
  read its pixels.
- **Stock cards** (`x/stock.rs`). A post whose text has a cashtag X knows an asset by shows
  the asset as a stock card: `XPost.stock` (a `FeedStock`) is the first of the post's
  `Tweet.stocks` with a symbol (`stock::card`), with X's name for it, a link to the cashtag's
  search on X (`x.com/search?q=%24SPCX&src=cashtag_click`) and `quotes: "x"`. A repost shows
  the original's; a quoted post's cashtags give no card, and neither does a cashtag X names
  no asset for. X also takes words spelled with a `$` for cashtags (the band "$uicideboy$"),
  told apart from an asset only by having no name, as an index has none either (`$SPX`,
  `$VIX`; measured on 2026-12-25). So one without a name is taken for an asset
  (`stock::is_ticker`) unless it is longer than 6 characters (before a `.` or `_`) or the
  text has it only with a `$` at its end too; one with a name always is. Migration
  `0008_x_false_stocks` took the cards of the long ones off the posts stored before. An
  asset X tells no price of (an index) shows its card without one. Reading posts costs no request more for it: the assets come with the posts
  (the bridge's `"stocks"`). The payload holds no price, and no logo either: a logo's address
  cannot be told from the ticker (`abs.twimg.com/finance/v1/stock/BTC.png` is a fund's logo,
  not Bitcoin's, which is `finance/v1/crypto/bitcoin/native.png`), so it comes with the
  price. The price is asked when a card is shown: the card's
  `GET /api/v1/stocks/x/<symbol>` reaches the `x` stock resolver (`XStocks`), which asks
  `XApi::stock`, the bridge's `stock`. `stock::quote` reads X's answer leniently into a
  `StockQuote`: `units` (a string or a number) and `nanos` as the price, the currency, the
  day's change, the points in time's order and the logo, only at an `https` address (X's are
  128 px PNGs, the one size it has). X allows 50 of these requests in 15 minutes, so
  `TwscrapeApi` keeps each answer, a missing asset's too, for 5 minutes (`STOCK_KEPT`; 500
  symbols at most), asks for one asset at a time (cards waiting for the same one share the
  answer) and, once X's limit is met, asks nothing until it resets (a minute, `HELD`, where X
  does not say when): `Kept` (`sources/kept.rs`), as for profiles. A ticker therefore costs one request in 5 minutes however many
  cards, tabs and feeds show it, and about 16 tickers on screen at once spend the whole
  limit; past it the route answers 503 and the cards keep what they show. A symbol that is
  none is never passed to X.
- **Profile previews** (`x/profile.rs`). `GET /api/v1/profiles/x/<handle>` reaches the `x`
  profile resolver (`XProfiles`), which asks `XApi::profile`. `profile::profile` reads the
  account into a `FeedProfile`: the person as a post's author is read (`post::user`: the avatar
  as uploaded, the badges, the organization's among them), the bio through `x/text.rs`, so its
  links are their targets and its mentions link to x.com, the location, when it joined, and
  the two counts. The banner's plain address (`pbs.twimg.com/profile_banners/<id>/<n>`) is the
  original, usually 1500x500 and smaller where the account uploaded less (1024x342 and 500x167
  turned up), so no size is given; X makes the smaller ones on request (`/600x200`). A date
  before X opened (2006) is none: twscrape says 1970 where X gives no date. What an account
  costs: nothing when `TwscrapeApi` kept the answer (15 minutes, `PROFILE_KEPT`, 500 accounts
  at most, "no such account" too) or a page read within the day told of it (`known_profile`:
  the author of any post read, which is most names in a feed; it does not wait for a poll
  under way), else one `UserByScreenName` request, of which X allows 150 in 15 minutes
  (measured on 2026-12-25), apart from every limit the feeds poll on. So a count may be up to
  a day old. Past the limit the route answers 503 until it resets, for the accounts not known.
- **Parent posts** (`x/parent.rs`). `GET /api/v1/posts/x?url=https://x.com/<handle>/status/<id>`
  reaches the `x` post resolver (`XPosts`). `status_id` reads the id out of the link (that
  form alone, the id digits), which is the `external_id` of X's items, so a parent that is in
  one of the user's feeds is told from there, its poll's votes as last read, unless its
  translation is still to be asked for (`XPosts::stands`). Else
  `XApi::post` asks the bridge's `post`, one `TweetDetail` request, and `parent::post` maps the
  answer as a feed's posts are (`x/post.rs`). `TwscrapeApi` keeps it for 15 minutes
  (`POST_KEPT`, 500 posts at most, "no such post" too). Nested quoted posts are looked up on the
  same queue, so previews can use up what those need for a window; what the feeds poll on is
  counted apart. Past the limit the route answers 503 until it resets.
- **Deleted posts** (`Census` in `x/timeline.rs`). X tells of no deletion: later reads just come
  without the post. So a feed asks which of its posts X still has, with its first poll and then
  every 5 minutes (`CENSUS_EVERY`) while it runs: its newest 100 (`CENSUS_POSTS`), and 100 of
  the older ones, which take turns (in a feed of 500, each about every 20 minutes). The bridge's
  `standing({ids})` asks for 100 posts in one request (twscrape's `tweets_by_ids_raw`, queue
  `TweetResultsByRestIds`, of which X allows 500 in 15 minutes, apart from every limit the feeds
  poll on), so a feed costs 6 in 15 minutes at most. Between those, a feed that comes newest
  first asks at once about a post that a poll missed (`Census::missed`): one it holds that is
  newer than the oldest entry the poll read and was not among what it read. It was deleted, most
  likely, but X also leaves posts it has out of a search, so nothing is marked before X says so,
  and each is asked about once. A deletion near the top thus shows with the next poll. How far a
  poll read is told by the timeline's entries that are a post of their own (the bridge's
  `"listed"`, `Tweet.listed`): the home timeline's conversations bring along the older posts
  replied to. An older version of an edited post is not deleted: X still has it (measured the
  same day). X answers `{}` for a post it does not have
  (measured on 2026-12-28 with a deleted post and an id of none). One it answers of in another
  way (`TweetUnavailable`: a protected account), and any missing from a reply with errors, is
  left out and stays as it is. A deleted post is emitted again with `XPost.deleted`, the rest as
  stored, and one X has after all without it. A repost goes by the original (`post::shown_id`, the
  id in the payload's `url`), a quoted post is not asked about. `{}` says that a post is gone and
  not why: whether X answers so for the posts of a suspended or deactivated account was not
  measured, and such a post would read "Deleted" too. A failure or X's limit costs the marks alone.
- **Hashflags** (`x/hashflags.rs`). X shows a small picture after some hashtags while a
  campaign runs (a team's logo after `#GoVols`). `Hashflags` is X's list, by hashtag in any
  case; `icon(tag)` is the picture while the campaign runs, as a `FeedIcon` with the
  campaign's end as `until`, so a stored post stops showing it then. It goes on the hashtag's
  span in a post's text and translation, in a quoted, reposted or parent post, in a bio
  (`x/text.rs`) and in an article (`x/article.rs`: where formatting splits a hashtag, on its
  last piece), and in trends on a title that is a hashtag (`title_icon`) and on the topics a
  description names. `TwscrapeApi::refresh_hashflags` reads the list before a search, a home
  timeline or trends are read, unless the one held is fresh: 30 minutes (`HASHFLAGS_KEPT`, the
  `max-age` X gives it). A failed read costs the pictures alone: it is logged, the list held
  stays and X is asked again after 5 minutes (`HASHFLAGS_RETRY`). Profiles and parent posts,
  which a reader waits for, use the list held and ask for none. Posts stored before gain a picture only when they
  are read again.
- **Like animations** (`x/hashflags.rs`). Some campaigns replace the animation X plays when a
  post is liked. They come in the same list, at no request more: an entry's `animations` with
  the `context` `Like`, each with a Lottie file (`asset_url`) and a `priority`. An entry may
  have one and no picture. `like_animation(text)` is a post's, by the rule of X's web client
  (read from its script on 2026-12-26): the campaign's word or phrase is anywhere in the post's text, in any
  case, with or without a `#` ("kickoffs" has "Kickoff"), while the campaign runs; of several, the
  lowest `priority` wins, and one without a priority comes last. The text is X's own
  (`rawContent`), so a word found only in a link's target counts for nothing. It goes in
  `XPost.like_animation` with the campaign's end as `until`; a repost goes by the original's
  text, and a quoted or parent post, which shows no likes, has none. Posts stored before gain
  one only when they are read again. Of 60 posts found by "touchdown" that day, 58 had one: the
  other two did not say the word in their text.
- **Web.** `sources/x/XItem.svelte` renders an `XPost` (`kit/Post.svelte` with X's counts:
  views and bookmarks too); each X source's `sources/<id>/index.ts` points at it (`x_search/index.ts`).
  With the widget's `highlight_matches` option on (only `x_search` offers it), it passes
  `Post` a matcher of the feed's `match_terms` (`highlight`). `x_search` and `x_home` give
  each widget `stock_cards` ("Show stock cards", on by default), passed to `Post` as `stocks`.
  Both name the `x` profile and post resolvers (`profiles: 'x'`, `posts: 'x'`).
  Both have their threads merged (`threads`): a self-reply's `reply.url` and its parent's
  `url` are the same string, `https://x.com/<handle>/status/<id>` with the author's handle as
  X spells it (twscrape makes the one, `reply` in `x/post.rs` the other; a test there holds
  them together), so posts stored before merge too.
  Media loads straight from X's CDNs (`pbs.twimg.com`, `video.twimg.com`) in the browser.
  `video.twimg.com` answers 403 to a request whose `Referer` names another site, which is why
  `app.html` sets the page's referrer policy to `same-origin` (no `Referer` leaves Overlord
  for any media host).

**Add a kind of X query** (a user's posts, a list, ...) as a sibling source, with its own
config form:

1. `bridge.py`: an `async def` that calls twscrape and returns the same envelope as `search`
   (`_read_posts` does, with the `budget` of the operation's queue).
2. `XApi`: a method for it, implemented in `TwscrapeApi` (and in the fake in `tests/x.rs`),
   and a `Queue` for the operation it asks, whose budget the method reports to the pacer
   (`TwscrapeApi::posts`).
3. `x/<kind>.rs`: a `Source` with id `x_<kind>`, registered in `SourceRegistry::builtin` with
   the shared `XApi`. Give it `timeline::interval_field()` among its fields and make its `run`
   one call: `timeline::poll(&ctx, order, &*self.api, queue, |reach| ...)`, whose
   closure asks the `XApi` for the posts within `reach`. The poll emits `post::item(&tweet)`
   for each post, remembers the newest, reports X's rate limit, watches the broadcasts that
   have not ended and, on auto, paces itself by the queue's budget.
4. `web/src/lib/sources/x_<kind>/index.ts`:
   `defineSource<XPost>({ id, icon, item: XItem, rowHeight: POST_ROW_HEIGHT, threads: true, profiles: 'x' })`.
5. Extend the stub in the bridge test and add a supervised test.

## GitHub source

`github_activity` (`server/src/sources/github/`, "GitHub Activity") shows, read-only, what
GitHub's own home page does: what the people and organizations an account follows
are doing. The account is the one `GITHUB_TOKEN` is of; there is no setting for
another. Its config is a switch for each kind: `stars`, `repositories` (created or forked) and
`follows`, on by default, `releases` and `repository_activity` (issues and pull requests opened, closed,
merged or reopened). `validate` refuses a config with all of them off.

Releases, issues and pull requests come from another place than the rest, because `GET /users/{username}/received_events` tells what
anyone does in the repositories of the *organizations* the account follows and some of what the
*people* it follows do, but not most of their stars: of 300 events read on 2026-12-26 it had 52
stars and 29 forks, and none of the stars GitHub's own page showed. The maker chose the followed
people for Stars and Repositories (2026-12-26), which is what GitHub's page shows. Of the 123
releases, issues and pull requests in those events, 99 were in a followed organization's
repository and 24 by a followed person. Whether the account stars or watches a repository did not
matter: 18 of the 23 repositories were not starred, and none was watched. So nothing in the app
says "watched" of them, which on GitHub is another thing.

- **People** (`people.rs`, for `stars`, `repositories` and `follows`), every 5 minutes
  (`PEOPLE_INTERVAL`): the account's `viewer.following` over GraphQL, then the 10 newest stars
  and 5 newest repositories of each person, 10 people a request (`PEOPLE_A_REQUEST`) and 3
  requests at once. GitHub gives up on a query after 10 s, which 20 people came near; 49 people
  took 8 s this way, at a point of the 5,000 an hour a request. One that still takes too long
  (a 502 or 504, `Refusal::TooSlow`) is asked again in halves (`GitHub::in_batches`). An
  account that follows more than 100 (`PEOPLE_A_ROUND`) has them take turns, a hundred a round,
  since GitHub also limits the time it spends on an account in a minute. A round brings the
  100 newest things done; it keeps no cursor, since the `external_id`s
  (`star:<user>:<repository>`, `repository:<id>`) are the same each time. It tells neither of a
  private repository made public nor of sponsorships.
- **Follows** (`follows.rs`), with the same round. GitHub's API has no date of a follow and no
  event of it (checked on 2026-12-28), so one is found by comparing whom a person follows with
  whom they followed when last asked about (`State::follows`, saved, by person), and is dated
  when it is found: after a time nobody watched the feed, that is when it is opened. A
  person's first read only says whom they follow by then, so it shows nothing. The people come
  over GraphQL, the 20 newest, newest first (`newer`: those before the first known one, so an
  unfollow brings up no old follow). GraphQL leaves organizations out, so those come from REST's
  `/users/{login}/following`, which has both in the order the accounts were made and must be
  read whole: up to 5 pages (`PAGES`), nobody's who follows more. That is a request a person
  a round, asked with the `ETag` of the last answer, which costs nothing when nothing changed.
  Users and organizations followed in one round are not known in their order to each other.
- **Events** (`events.rs`, for `releases` and `repository_activity`): `received_events` as often
  as GitHub's `X-Poll-Interval` allows (60 s at least), with the `ETag` of the last answer, so
  that one that has not changed costs nothing. GitHub has 3 pages of 100. Neither the order nor
  the ids of events follow time, so a poll reads pages until one holds an event of the first
  page last read (`State::seen`, saved). GitHub may tell of an event hours late. Other people's
  stars and forks, pushes, comments, reviews and labels are skipped. An event says of a pull
  request its number and not its title.
- **Details** (`details.rs`): what each repository is (description, language with GitHub's
  colour, stars, its owner's picture and whether that is an organization) and the titles of
  pull requests, up to 50 repositories a GraphQL request, and what the people of the events are
  called, up to 100 a request (an event tells a login alone; `Happening::unnamed`), all kept for
  an hour. An account that was followed (name, bio, repositories, and a person's followers, which
  GraphQL does not tell of an organization) is asked about once, up to 50 a request, and not kept. What the token cannot see is kept as such, and shows by its name alone.
- Both halves of a first poll go out in one `emit`, since what a feed's first emit brings is not
  announced and what a second does is. A poll that fails stores nothing and moves no cursor.
- **`GitHub`** (`client.rs`) makes every request; the feeds and the previews share one. A
  refusal is a `RateLimited` (429, or a 403 that says so; GraphQL's `RATE_LIMITED`), which
  stalls the feed until the limit resets, a `TooSlow` or a `Failed`. A token that is missing or
  rejected fails the feed with a message that names the variable. `GitHub::at` takes the
  address of another server: `tests/github.rs` runs the source against a fake.
- **The payload** is a `GitHubActivity`: an `author` (a `FeedUser`: the name they have set, empty
  without one, and their login as the `handle`; an app, `dependabot[bot]`, has its name, a "Bot"
  badge and no handle, which could be a person's), the `action`, a `url`, a `summary` in words (for
  notifications), the `subject` (an issue's, pull request's or release's
  title and number) and the `repository`, or the account `followed` (a `GitHubAccount`) in its place. When one was forked, `repository` is the fork and
  `forked_from` the original (absent when it is gone or cannot be seen). A release's notes are left out: they are Markdown.
- **Profiles** (`profile.rs`): the `github` profile resolver tells a person's name, picture, bio,
  location, date and counts, one request each, kept for 15 minutes (`kept.rs`, as X's). GitHub
  has no banner.
- **Web** (`sources/github/`): `ActivityItem.svelte` lays an activity out as `Post` does a post:
  the avatar, the name and `@handle` (the handle alone for someone who has set no name) and its
  age, then what was done ("Starred a repository") where a post has its text, as the maker
  decided (2026-12-26; in `text-muted-foreground` after a 14 px icon of the action, `ICONS`), then a repository card (`RepositoryCard.svelte`), an account card (`AccountCard.svelte`) or, of an issue, a pull
  request or a release, the repository's name (and the number) over its title. GitHub has no
  page for the event itself, so the row is no link (no `postLink`) and its age is none
  either, as the maker decided (2026-12-26): the links are the person, the card, the title (and
  the number, which goes where it does and is no tab stop) and the repository's name. `activity.ts` reads the payload and holds the words. See "Repository
  cards" under [Front-end behaviour](#front-end-behaviour-worth-knowing).

## Recipe: add a widget type

Widget types are discovered from `web/src/lib/widgets/<kind>/index.ts`. The server stores
`kind` as an opaque string (lowercase `[a-z0-9_-]`, starting with a letter, at most 64
characters) together with free-form JSON
`settings`, so most widget types need **no server change**.

```ts
import Clock from '@lucide/svelte/icons/clock';

import { defineWidget } from '../types';
import ClockWidget from './ClockWidget.svelte';
import ClockSettings from './ClockSettings.svelte';   // optional

export default defineWidget<{ timezone: string }>({
	kind: 'clock',
	name: 'Clock',
	description: 'The time in a chosen zone.',
	icon: Clock,
	defaultSize: { w: 6, h: 6 },      // grid cells; 12 wide is one slot (see "Columns" below)
	minSize: { w: 3, h: 3 },          // `w` must divide 12
	usesFeed: false,                  // true => it has a feed; `defaultSource` names the source it starts on
	defaultSettings: { timezone: 'UTC' },
	component: ClockWidget,
	settingsComponent: ClockSettings
});
```

- `component` receives `WidgetProps<S>`: `{ widget, settings, source }`. `settings` is
  `defaultSettings` merged with the stored settings. It renders inside `WidgetFrame` (header,
  drag handle, menu), so render only the body and fill the available height (`h-full`,
  `min-h-0`, own scroll).
- `headerAction` (optional) is a control in the widget's header, before the settings button
  (the feed's notification button, `widgets/feed/NotifyButton.svelte`). It receives
  `WidgetHeaderActionProps<S>`: `{ widget, settings, title, onsettings }`; `onsettings(next)`
  saves the whole settings object (failures show a toast). It shows on a locked dashboard too,
  and is hidden while the settings panel is open (its Save would undo the change) or a removal
  is confirmed. Render one `size-7` ghost icon button, like the header's own.
- `settingsComponent` receives `{ settings }`, an editable reactive copy that the panel binds:
  declare it `let { settings = $bindable() } = $props()` and mutate it directly; the widget's
  settings panel saves it. It renders inside the widget's own frame, so it must
  work at the widget's `minSize` too. Settings must stay JSON-serializable and under 32 KB.
- A widget that needs live data should set `usesFeed: true` and read items with
  `feedStore(widget.feed.id)`, a `$derived` (the widget may switch feeds). As it is created it
  calls `keepLive(() => store)` (`widgets/status.svelte.ts`), as
  `widgets/feed/FeedWidget.svelte` does: that retains the store while the widget shows it
  (several widgets on the same feed share one store and one subscription) and has the frame's
  live light show the feed's status. It wraps what it draws in `widgets/LiveBody.svelte`
  (`store`, `empty`, `emptyText`, and a `children` snippet given the store), which shows the
  states with nothing to draw: no data source, loading, empty, a failed load with Retry, and a
  failing or stalled source above what the store still holds. A widget showing a list source's list sets
  `sourceOutput: 'list'` and reads it with `listStore(widget.feed.id)`
  (`feeds/list.svelte.ts`, kept live and wrapped the same way), as
  `widgets/list/ListWidget.svelte` does. Both stores are a `LiveStore`
  (`feeds/live.svelte.ts`: `retain`, `status`, `loading`, `error`, `refresh`); a store of
  another shape of feed data extends it (`refresh`, `pushed`) and is shared through
  `sharedStores`.
  Only sources of the type's `sourceOutput` (`feed` by default) are offered
  (`acceptsSource` in `widgets/registry.ts`). A widget with a feed always has a source: it
  is added on `startingSource` (its `defaultSource`, else the first accepted source that
  needs no configuration), and the settings of one without a source it accepts start on it
  too, so saving attaches it; the source select cannot be cleared.
- A widget that needs data no source provides should get a new source rather than calling
  external APIs from the browser.
- A widget states that it has nothing to show, or that its data failed, with
  `widgets/Report.svelte` at the top of its body (see "Web" under
  [Conventions](#conventions)); the feed and the list do through `LiveBody`.
- Widgets must work at their `minSize` and in the mobile deck, where they are full width and
  full height. Sizes are in cells, about 40 px wide and a 24th of the window high on every
  screen (see "Columns" under [Front-end behaviour](#front-end-behaviour-worth-knowing)). A
  `defaultSize.w` of 12 is one slot, and a screen shows a whole number of slots, so such
  widgets fill it side by side; a smaller widget's divides 12. A `minSize.w` must divide 12
  too, or widgets at their smallest fill some screens and not others: the feed's 6 gives 8,
  10 or 16 across on a 1080p, 1440p or 2160p screen, where 8 would fill the 1080p one and
  leave half a widget's room on the 1440p one. `grid/screen.test.ts` checks both for every
  widget type. Raising a `minSize` is safe: on load the dashboard grows
  smaller widgets and moves them where needed (`fitMinSizes`, `DashboardStore.load`).

## Recipe: add an API route

1. Add the handler in `server/src/api/<area>.rs`. Take `CurrentUser` and `State<AppState>`,
   return `Result<ApiJson<T>, AppError>` and scope queries by `user.id`. One that changes a
   dashboard or its widgets also takes `ClientId` and makes the change through a
   `DashboardWrite` (see "Open dashboards stay in step" under [Architecture](#architecture)).
2. Route it in `api/mod.rs` under `/api/v1`.
3. Put queries in `server/src/db/`. Add `#[derive(TS)] #[ts(export)]` to new request and
   response types.
4. Add a typed method to `web/src/lib/api/client.ts` and re-export any new types from
   `web/src/lib/api/types.ts`.
5. Add an integration test in `server/tests/api.rs`.

## Migrations

- Add `server/migrations/NNNN_description.sql`. Never edit a migration that has shipped. The
  binary applies pending migrations at startup.
- Migrations must be forward-only and safe on existing data: add columns with defaults, and
  backfill before adding constraints.
- `feeds.config_hash` is `md5(config::text)` on the normalized config, unique per user and
  source among shared feeds. If normalization ever changes, write a migration that keeps the
  hashes consistent. Stored configs that the new rule makes equal would break that index:
  merge their feeds in the same migration, as `0007_unique_terms` does (the oldest keeps its
  items and state, the widgets of the others move to it, the others are deleted). Test such a
  migration against `SourceRegistry::normalize_config` (`tests/migrations.rs`), so the SQL and
  the Rust rule cannot drift apart unnoticed.

## HTTP API (`/api/v1`)

Errors look like `{"error": {"code": "not_found" | "bad_request" | "forbidden" | "conflict" | "unavailable" | "internal", "message": "..."}}`.

| Method & path | Body / query | Returns |
|---|---|---|
| `GET /health` | | `{status:"ok"}`, or 503 if the DB is down |
| `GET /sources` | | `SourceMeta[]` (id, name, description, config fields) |
| `POST /sources/{id}/check` | `CheckConfig {config, text?}` | `ConfigCheck {error, budget, config}`: the error saving the config would give (`null` when valid) and its `ConfigBudget`, if the source has a limit. With `text`, the config is first set from it (`Source::apply_text`) and returned in `config`; a text over `MAX_CHECK_TEXT` (10,000) characters is not read, which `error` says. Stores nothing and asks upstream nothing |
| `GET /dashboards` | | `Dashboard[]` |
| `GET /dashboards/{id}` | | `{dashboard, widgets: Widget[]}`; each widget embeds its `feed` (`Feed {id, source, config, match_terms}`: `match_terms` is what the source finds the feed's items by, empty unless it searches) |
| `PATCH /dashboards/{id}` | `UpdateDashboard {name?, locked?, widget_margin?, widget_radius?, animate_arrivals?, arrival_ms?, autoplay_animations?, blur_explicit?, translate_posts?, theme?}` (name trimmed, 1–100 characters; `widget_margin` and `widget_radius` are `none`, `small`, `medium` or `large`; `arrival_ms` is 100–2000; `theme` is `system` or `obsidian`) | `Dashboard` |
| `POST /dashboards/{id}/widgets` | `CreateWidget {kind, title?, icon?, layout, settings?, feed?: {source, config}}` | `Widget` (201) |
| `PATCH /widgets/{id}` | `UpdateWidget {title?, icon?, settings?, layout?, feed?: FeedSpec \| null}` | `Widget` |
| `DELETE /widgets/{id}` | | 204 |
| `PUT /dashboards/{id}/layout` | `{items: [{id, layout: {x,y,w,h}}]}` | 204 |
| `GET /feeds/{id}/items` | `?limit=1..200 (50)&cursor=` | `{items: FeedItem[], next_cursor}`, newest first |
| `GET /feeds/{id}/list` | | `FeedList {items: ListItem[], updated_at}`: a list source's current list, in its order (empty, `updated_at: null`, before the first push) |
| `GET /media/{resolver}/{key}` | | 302 to where the media plays from now (`Location`, an `https` address; `no-store`, and no `Referer` goes with it): a video whose address does not last has this path as its URL (see "Media whose address does not last" under [Recipe: add a data source](#recipe-add-a-data-source)). 404 for a resolver or a key there is none of, or nothing to play; 503 `unavailable` with `Retry-After` while upstream limits the asking |
| `GET /stocks/{resolver}/{symbol}` | | `StockQuote {price?, currency?, change_percent?, points?, logo?}`: what the asset of a stock card trades at now (`no-store`), asked by the card when it is shown (see "A traded asset an item names" under [Recipe: add a data source](#recipe-add-a-data-source)). 404 for a resolver there is none of, a symbol that can be none, or an asset nothing is known of; 503 `unavailable` with `Retry-After` while upstream limits the asking |
| `GET /profiles/{resolver}/{handle}` | | `FeedProfile {user, banner?, bio?, location?, joined_at?, following?, followers?, following_url?, followers_url?}`: the person a profile preview is of (`no-store`), asked by the card as it opens (see "The profiles of the people in posts" under [Recipe: add a data source](#recipe-add-a-data-source)). 404 for a resolver there is none of, a handle that can be none, or a person nothing is known of; 503 `unavailable` with `Retry-After` while upstream limits the asking |
| `GET /posts/{resolver}` | `?url=` (at most 512 bytes) `&translate=` (`false`; whether to ask upstream for a translation it did not send) | `FeedPost {author, published_at?, body?, translation?, media?, poll?, url?}`: the post a reply is to, by its link (`no-store`), asked by the card as it opens (see "The posts that replies are to" under [Recipe: add a data source](#recipe-add-a-data-source)); from the user's stored items if one is it, else from the resolver. 404 for a resolver there is none of, a link that is not one of its posts', or a post nothing is known of; 503 `unavailable` with `Retry-After` while upstream limits the asking |
| `GET /ws` | | WebSocket upgrade |

- **Grid.** A dashboard has one grid, the same for every screen: 24 rows (`GRID_ROWS`), which
  always fill the window's height, and columns counted from the left, of which each screen
  shows as many as it has room for (see "Columns" under
  [Front-end behaviour](#front-end-behaviour-worth-knowing)). Layouts are in those cells. The
  server knows nothing of screens: a layout must lie within 192 columns (`GRID_MAX_COLUMNS`:
  16 slots, more than any screen shows) and the 24 rows (`x + w <= 192`, `y + h <= 24`),
  which every layout write (create, `PATCH /widgets`, `PUT /layout`) checks
  (`GridLayout::validate`). `PUT /layout` locks the dashboard's row `FOR UPDATE`
  (`db::dashboards::lock`), since it goes on to update it: saves of one dashboard take turns.
  The bounds live in `server/src/models.rs` **and** `web/src/lib/grid/screen.ts` (`GRID_ROWS`,
  `MAX_COLUMNS`); change both together (a test in `models.rs` reads the web app's file and
  fails when they differ). Dashboards once had a `grid_size` (24, 36 or 48 cells a side);
  migration `0002_one_grid` moved each widget to the same area of the one grid, every edge to
  the nearest line.
- **Cursors.** A cursor is `<published_at>_<id>`, built from the last item of a page. The
  client builds cursors itself (`cursorFor` in `api/client.ts`).
- **Icons.** `icon` overrides one widget's icon with a name from the web app's set
  (`web/src/lib/widgets/icons.ts`) or an emoji, stored as `emoji-` and its code points in
  lowercase hex joined by `-` (`emoji-1f680` for 🚀; `widgets/icon-emoji.ts`); the server only
  checks the format (kebab-case, at most 64 characters). Empty means the default icon: the
  source's for feed widgets, else the widget type's. Unknown names also fall back to the
  default.
- **Feeds in `PATCH`.** `feed` absent leaves the feed unchanged, `null` detaches it, and a
  value switches the widget to that source and config.

## WebSocket protocol (`/api/v1/ws`)

JSON text frames, tagged by `type` (`server/src/realtime/protocol.rs`, protocol version 1).

- Client → server: `subscribe {feeds: uuid[]}`, `unsubscribe {feeds: uuid[]}`,
  `subscribe_dashboard {dashboard_id}`, `unsubscribe_dashboard {dashboard_id}`. A feed's
  source runs while some connection is subscribed to the feed, and for a minute after.
- Server → client:
  - `hello {protocol}` arrives first.
  - `subscribed {feed_id, status}`: load the feed head (or a list source's list) over REST now.
  - `items {feed_id, items}`: new or updated items, newest first; merge by `id`.
  - `list {feed_id, list}`: a list source's new list (`FeedList`); replace the one shown.
  - `status {feed_id, status}`: `status.state` is `idle` (nobody watched the feed, so its
    source is not running; the subscription starts it), `starting`, `ok`, `warning` (the
    source runs but is held up, as by a rate limit) or `error`, plus `message`, `updated_at`
    (since when it has had this state and message) and `due_at`, if known: the next refresh
    (`ok`), the end of what holds it up (`warning`) or the next attempt (`error`). A polled
    feed sends one each time it refreshes, since `due_at` moves.
  - `resync {feed_id}`: reload the head. The client fell behind, or the feed's source was
    started for a watcher and has stored what the feed missed.
  - `error {message, feed_id?}` (`feed_id` null for a dashboard subscription refused).
  - `dashboard_subscribed {dashboard_id}`: reload the dashboard over REST now.
  - `dashboard_changed {dashboard_id, origin}`: the dashboard or its widgets were saved;
    reload it unless `origin` is this client's `X-Overlord-Client` id (null when the request
    had none, or when the client fell behind and messages were dropped).
- The server pings every 25 s. The limits are 512 feed and 16 dashboard subscriptions per
  connection and 64 KB messages. A frame that cannot be sent within 15 s (`SEND_TIMEOUT`: the
  client stopped reading) ends the connection. The answers to one `subscribe` (a `subscribed`
  or `error` per feed, in the order asked) are written out together.
- The `Origin` header must match the host or be listed in `OVERLORD_ALLOWED_ORIGINS`.
- Every route (the WebSocket and the pages included) first passes `api/host.rs`: `Host`, and
  `X-Forwarded-Host` if present, must be an IP address, `localhost` or a name in
  `OVERLORD_ALLOWED_HOSTS` (or the host of an allowed origin). This stops DNS rebinding,
  which would otherwise make a malicious page "same-origin". Requests without `Host` pass.
- The web client (`api/realtime.svelte.ts`) reconnects with backoff up to 30 s and
  resubscribes. It reconnects immediately when the tab becomes visible or the browser goes
  back online.

## Seams for users, dashboards and auth

- **Auth.** `auth::CurrentUser` is the only place that decides who the caller is. It returns
  the default user today. Adding auth means resolving a session or token there (and in
  `/ws`) and adding login routes. Handlers don't change.
- **Users.** Every row is owned through `users` (`dashboards.user_id`, `feeds.user_id`), and
  every query is scoped by it. Feeds are shared only within one user.
- **Dashboards.** The API is already multi-dashboard. `DashboardStore.load(dashboardId?)`
  loads the first dashboard by default. A dashboard switcher needs a route parameter and a
  create/delete API (rename exists), not a new data model.

## Front-end behaviour worth knowing

- **Sidebar.** Navigation is shadcn-svelte's Sidebar (`sidebar/Sidebar.svelte`, inside the
  `Sidebar.Provider` and `Sidebar.Inset` in `+page.svelte`): the logo (`brand/Lockup.svelte`,
  24 px high: the mark alone on the collapsed rail), the dashboard name,
  dashboard settings, the lock and the collapse toggle. On desktop it collapses to a 3rem rail
  of icons whose labels show as tooltips, and slides open to 16rem (the toggle, its rail edge or
  Ctrl/⌘+B). The grid is always laid out beside the collapsed rail
  (`SIDEBAR_COLLAPSED_WIDTH` in `sidebar/state.ts` mirrors `ui/sidebar/constants.ts`), so
  expanding the sidebar never resizes widgets: it pushes the grid right, which then scrolls
  horizontally. The provider keeps the choice in
  shadcn's `sidebar_state` cookie (7 days); `initialSidebarOpen()` reads it at startup
  (collapsed without it). On phones the page has a header with the dashboard's name, the wordmark
  (`brand/Wordmark.svelte`) at its end and `Sidebar.Trigger`, which opens the
  sidebar as a sheet; actions that open a dialog close it first. Add an item as a
  `Sidebar.MenuItem` with a `Sidebar.MenuButton` (give it `tooltipContent`).
- **Dashboard settings.** "Dashboard Settings" replaces the sidebar's menu with the settings
  (`sidebar/DashboardSettings.svelte`, loaded on demand) instead of opening a dialog. Each
  control saves as soon as it changes; there is no Save button. Several saves may be on their
  way at once, so `DashboardStore` shows each change itself and takes nothing from a save's
  response but a rename's name: its other fields are the server's when it answered, older than
  what the tab has changed since. The theme, widget spacing and corner
  rounding are `ChoiceCards`, each option drawn as a small SVG (`sidebar/previews/`): the
  theme's colours, four widgets that far apart, a corner of that radius. On desktop the sidebar is
  forced open meanwhile: `+page.svelte` passes the provider `open` as
  `sidebarOpen || configuring`, so the expansion is neither stored in `sidebarOpen` nor in the
  cookie, and closing the settings (the close button or Escape) returns the sidebar to how it
  was. Collapsing the sidebar (the rail or Ctrl/⌘+B) closes the settings too. On phones they
  show in the open sheet; closing them goes back to the menu, and closing the sheet resets
  them. Focus moves to the panel on open and back to the "Dashboard Settings" button on close.
- **Desktop (≥ 768 px).** The grid fills the window's height exactly:
  row height follows the window height, so there is no vertical scrolling. Its width is the
  screen's less the collapsed sidebar's (`screen.availWidth`, or the window's if that is wider), so column width
  follows neither the window nor the sidebar, and it has as many columns as the screen shows (see "Columns"): a window narrower than the screen (or an expanded sidebar) scrolls horizontally, but only as
  far as the rightmost widget reaches (empty columns beyond it are clipped). Hovering an empty cell shows a "+"
  (`grid/AddCellButton.svelte`); clicking it adds a widget at that cell, and pressing on it and
  dragging picks a rectangle of cells instead (outlined, with its size, while dragging; red and
  ignored if it covers a widget; Escape cancels). On release the area stays outlined and the add
  menu (`components/AddWidgetMenu.svelte`, a shadcn `DropdownMenu` anchored beside the outline,
  loaded on demand) opens: the widget types. Picking one adds it at once with its default
  settings; a widget with a feed starts on its type's `defaultSource` (`demo` for the feed,
  `demo_list` for the list), or the first source it accepts (`acceptsSource`: one of its
  `sourceOutput`) without a required field that has no default (`initialSource` in
  `sources/config.ts`), with that source's default configuration. The widget's settings
  change the source and its configuration later. A feed widget type shows disabled when no
  source can be added that way. The empty dashboard's
  "Add widget" button opens the same menu; there is no other way to add a widget (none on
  phones once the dashboard has a widget).
  The widget takes the area, grown to the widget type's `minSize` where it is smaller (so a
  click gives a `minSize` widget with the cell as its top-left corner), shifted up and left as
  little as needed if the grown widget does not fit (`slotCovering`). It stays within the
  screen's columns that are in view, or the rightmost widget's right edge, whichever is further
  (`reachableColumns`), so it never widens the dashboard. A widget added without an area, or
  that does not fit around it, goes in the first free slot at its default size (within those
  columns first); when none fits, adding it fails with a message. While a mouse is over the page, dotted cell
  lines show behind the widgets, brightest around the pointer (`grid/GridGuides.svelte`; the bright spot is a layer moved with transforms, so pointer moves repaint nothing). gridstack owns item positions while you
  drag and resize. Resize handles sit in the gap around each widget, below its content, and
  fade in by pointer distance (`grid/reveal.ts`, styles in `app.css`). The `change` and
  `added` events update local layouts, which are saved in one debounced `PUT /layout` call,
  flushed with `keepalive` when the page is hidden.
- **Phones.** `MobileDeck` shows widgets in `(y, x)` order with scroll snapping. There is no
  layout editing on phones. Every widget is mounted, so each stays live (a feed announces new
  items from any page), but only one shows at a time: each is told whether its page has been
  reached, that is shown or next to the one shown (`getDeckPage().reached`, `grid/deck.ts`;
  none on the desktop grid, `hasDeckPage`), and stays so once it has. A feed renders no item
  before that (on the server too, which renders the first two pages' rows), so opening the
  dashboard costs what its first widgets do, not all of them. A widget with costly content
  should wait likewise.
- **Locking.** The lock button in the sidebar sets `dashboards.locked`. A locked dashboard
  keeps its layout: the grid is static (no drag or resize handles), the cell guides and "+"
  buttons are gone, widgets hide their settings and remove buttons and can't be renamed
  or given another icon, the dashboard can't be renamed, "Dashboard Settings" is hidden,
  and `DashboardStore.addWidget` refuses. The lock is a UI mode, not a permission: the server does not reject layout or widget changes on a locked dashboard.
- **Columns.** The desktop grid has no size setting: each screen shows as many columns as it
  has room for, at about the same size in pixels (`grid/screen.ts`). A **slot** is the width
  of a widget at its default size: 12 cells (`CELLS_PER_SLOT`), about 480 px (`SLOT_WIDTH`, a
  quarter of a 1080p screen). A screen shows the whole number of slots nearest to that
  (`screenSlots`, at least 2): 4 on a 1080p screen (48 columns), 5 on a 1440p one (60), 7 on a
  3440 px ultrawide (84) and 8 on a 2160p one (96). So widgets at their default width fill
  each of them side by side, with none cut off and no room left over, and a larger screen has
  room for more; widgets at their smallest do too, since a `minSize.w` divides 12 (the feed's
  6 gives 8, 10 and 16 across). The width counted is the screen's (`screen.availWidth`, or the
  window's if that is wider), so resizing a window never moves a widget. Layouts stay in cells
  from the left and are the same on every screen: a dashboard laid out on a larger screen
  scrolls sideways on a smaller one, as far as its rightmost widget, and one laid out on a
  smaller screen leaves free columns at the right of a larger one. `app.html`'s inline script
  sets `--screen-columns` with the same arithmetic (a test in `grid/screen.test.ts` runs it
  against `screenColumns`), so the server's page and the first paint have the screen's
  columns (48 without the variable), and `Grid`'s `measure` keeps it current. gridstack gets
  the screen's columns, or as many as the rightmost widget reaches if that is more
  (`wantedColumns`), and follows a change of either (the window moved to another screen, a
  far widget moved in another tab) with `grid.column(n, 'none')`, which keeps every position
  (`setColumns`: more columns before items move, fewer only after, never fewer than its items
  reach, and gridstack's remembered layout for the old count is dropped). The grid's extent
  carries `--grid-columns`, `--grid-rows` and `--grid-column-width`, which `GridGuides`,
  `AddCellButton` and gridstack's `--gs-column-width` are laid out from in CSS. Widgets grown
  to a raised `minSize` on load stay within 48 columns, or those in use if more
  (`DashboardStore`'s `fitMinSizes`), the same on the server and in the browser.
- **Widget spacing.** "Dashboard Settings" in the sidebar sets `dashboards.widget_margin`:
  `none` (widgets edge to edge), `small` (the default), `medium` or `large`. The server stores
  only the level; `WIDGET_MARGIN_PX` in `grid/constants.ts` maps it to gridstack's item margin
  (4, 8 or 12 px, so the gaps between widgets are shadcn's `gap-2`, `gap-4` and `gap-6`)
  on the desktop grid (the mobile deck keeps its own padding). The grid is padded by the same
  margin, so the gap at its edges (next to the sidebar, too) equals the gap between widgets. The change applies at once and
  is reverted if the save fails. When the margin is narrower than a resize handle, the edge
  handles straddle the widget's edge, above its content (`app.css`).
- **Corner rounding.** "Dashboard Settings" also sets `dashboards.widget_radius`: `none`
  (square corners), `small` (the default), `medium` or `large`. `WIDGET_RADIUS` in
  `grid/constants.ts` maps the level to shadcn's radius scale (`radius-md`, `radius-xl`,
  `radius-2xl`, written from `--radius`), and `+page.svelte` sets it as
  `--widget-radius` on the dashboard, on the grid and in the mobile deck alike. Widget
  frames use it through `rounded-widget`; the drag placeholder and resize outline read
  `--widget-radius` directly (`app.css`). Dialogs and other panels keep shadcn's own radii.
  Like the spacing, it applies at once and is reverted if the save fails.
- **Themes.** "Dashboard Settings" also sets `dashboards.theme`, a `ChoiceCards` row at the top
  (`sidebar/previews/ThemePreview.svelte`): `system` (light or dark, following the
  system) or `obsidian` (the default and the home theme, on pure black: the page, widgets and sidebar are
  `--n-0`, set apart by hairlines, menus and dialogs a step above; dark
  whatever the system asks for; the system's dark theme is the same roles one step up the
  neutral scale). The page names the theme in `<html data-theme>`: `app.html`
  holds `%overlord.theme%`, which `handle` (`hooks.server.ts`) replaces with `locals.theme`
  (set by the page's `load`, `knownTheme` keeps it to the themes there are), so the first
  paint has its colours, and `+page.svelte` keeps the attribute and the
  `<meta name="theme-color">` tags (`browserColors`) current. Like the other settings, it
  applies at once and is reverted if the save fails. To add a theme: add it to
  `DashboardTheme` (`server/src/models.rs`) and the column's check (a migration), to
  `DASHBOARD_THEMES` (`dashboard/theme.ts`, with its `--background` as the browser's colour),
  give it a `:root[data-theme='<theme>']` block in
  `app.css` that sets every role (and `color-scheme`) from the neutral scale, with the
  contrast of its text and boundaries computed on each surface (`brand/design-system.md`,
  "Colour"), add it to
  `@custom-variant dark` if it is dark, and give `ThemePreview` a picture of it.
- **Arrival animation.** "Dashboard Settings" also sets `dashboards.animate_arrivals` (off by
  default) and `dashboards.arrival_ms` (the slide's length, 100–2000 ms, default 300), which
  every feed widget on the dashboard reads through `getDashboard()` (List widgets too, for
  rows that move when the list is reordered). The speed slider runs
  from slow to fast (`dashboard/arrival.ts`) and saves when released. Its fill is a gradient
  from `primary` to a colour mixed toward `destructive` by the speed (`speedFraction`), and the
  "N ms" readout shakes on every step, harder and quicker the faster it is (`shakeAnimation`,
  transforms only; none under reduced motion). `ui/slider` takes `rangeClass` and `thumbClass`
  for that. The range lives in
  `ARRIVAL_MS` there **and** `ARRIVAL_MS_MIN`/`ARRIVAL_MS_MAX` in `server/src/models.rs`;
  change both together (the same test in `models.rs` compares them). Both apply at once and
  are reverted if the save fails.
- **Rolling counts.** With "Animate New Items" on, a count in a post's metrics row (`Metric`)
  rolls when an update changes it (`kit/RollingCount.svelte`): the characters that changed
  give way to the new ones, upward when the count grew and downward when it fell, over the
  dashboard's `arrival_ms` (a transform alone, clipped to the line: no fade). `countRoll` (`kit/count.ts`) finds
  them: "1.2K" to "1.3K" rolls the 2 alone, and a text of another length ("999" to "1K")
  rolls whole. A change the compact form does not show rolls nothing, nor does a count that
  has just mounted, nor any under reduced motion. At rest the count is plain text, so rows
  cost no more for it; another change during a roll starts a new one from the count it was
  going to. A poll's votes roll alike, each option's and their total (`PollResults`; the total is
  written in full, `RollingCount`'s `format`); its percentages do not. The count's tooltip has it
  in full, grouped as the reader's locale writes it (`formatNumber`: "1,234 likes").
- **Like animations.** A post whose likes have an animation (`like_animation`: X's, of a
  campaign's posts, or the demo's) plays it over the heart in its metrics row
  (`kit/MetricAnimation.svelte`, around a `Metric` with an `animation`). Nobody likes anything:
  once over, it fades (150 ms) into the grey heart. It plays
  - when the post first appears: the first time its likes are in view in a widget, on opening,
    arriving or scrolled to. Once a post and widget until the page is loaded again
    (`RowView.seen`, `kit/row-view.ts`, which `FeedRow` keeps while its content comes and goes);
  - when the count changes, up or down, though the compact form reads the same, while it is in
    view. The count rolls beside it;
  - when the mouse comes to the count, once a visit. `watchPointer` tells the mouse's own move
    from a row sliding in under a still one, which plays nothing, and does not wait for the
    `pointermove`: `SimpleTooltip` renders its trigger anew as the pointer enters it, and the
    move that brought it is lost. A touch plays nothing.

  The first two are the dashboard's "Animate New Items"; the third plays either way. Under
  reduced motion and past its `until` none does. A trigger while it plays changes nothing.
  - **The drawing.** As X draws it: centred on the icon, at 224.5% of its size, under the count.
    It takes no room and no pointer events, and the icon is hidden while it shows.
  - **The player** is lottie-web's light build that draws on a canvas (`lottie_light_canvas`,
    without the part that runs a file's scripts), a chunk of its own, loaded with the file when
    a post in view first needs them, and never otherwise
    (`kit/metric-animation-player.ts`). Files are kept by address; one that cannot be had or
    played leaves the heart alone and is not asked for again.
  - **The cost.** At most 8 play by themselves at once on a page (`MAX_PLAYING`): a post
    appearing meanwhile waits for its turn while it is in view, and a changed count is passed over. A post that
    leaves the view stops at once. With 7 busy feeds side by side whose every post had X's
    football file, the main thread was busy 26% of the time, against 12% without, and no frame
    was late (production build, headless Chromium, 2026-12-26). The same player drawing SVG
    took 56%: each of its frames had the browser go over all that is painted on the page.
- **Term lists.** A `terms` field (`FieldInput` `terms`, `components/TermsInput.svelte`) is
  edited one term at a time: a text box with an Add button (or Enter) adds what is typed, split
  into terms by `splitTerms` (`components/terms.ts`: spaces and commas outside double quotes and
  brackets; in an `all` field `a OR b` becomes one term `(a OR b)`, in an `any` field a bare `OR`
  is dropped; with the field's `prefix`, every term starts with it), leaving out terms already
  there (in any case). What was left out is said: a line under the text box names the terms
  typed again ("Already in the list: rust.", `text-xs text-muted-foreground`, since nothing
  failed and Save is not held back; `repeatedTerms` finds them) and their chips take a
  `border-foreground` outline, until the text box is typed in or the list changes. The text box
  is described by the line, and the live region says it too. The server holds a list to the
  same rule however a config reaches it (see "Config" under
  [Recipe: add a data source](#recipe-add-a-data-source)). Leaving the text box adds what it
  holds, so Save does not lose a term typed but not added. Each term is a chip with a remove
  button, with the field's `OR` or `AND` between them. Chips are dragged to reorder them (pointer
  events, so touch works too: the chip follows the pointer by a transform, a bar marks where it
  will go, found from the chips' boxes read once as the drag starts, `dropIndex`; Escape cancels)
  and slide into place (`animate:flip`, none under reduced motion). The chips are a `listbox`
  with one tab stop: arrow keys, Home and End move between them, Alt and an arrow key moves one,
  Delete or Backspace removes one, and Backspace in the empty text box goes to the last chip;
  changes are announced. The value stays one string, the terms joined by spaces, so a field can
  become `terms` without a migration.
- **Inline renaming.** The dashboard name (expanded sidebar) and widget titles use
  `components/EditableText.svelte`: click to edit, Enter or blur saves, Escape cancels. On a
  locked dashboard both are plain text. Both are set in `type-title`, whose capitals are a
  look: the text is stored, read out and copied as typed, and the field shows it as typed, in
  the type of any form value (`EditableText` puts its `class` on the text at rest only).
- **Widget frame.** `WidgetFrame` is a shadcn `Card` (header with settings and remove
  buttons, content) with a 1 px `border-border` outline (instead of the card's ring, so
  widgets stay apart when the spacing is `none`) and the dashboard's `--widget-radius`.
  Its title is `type-title`. Each corner of the outline is gold (`--tick`) for 10 px along both
  sides: the corner ticks. The frame clips what it holds, so nothing in it can draw over its
  border: `.widget-frame` (`app.css`) makes the border transparent and draws the hairline and
  the ticks as background layers under it. A widget with a feed has a live light after its
  title (`widgets/LiveLight.svelte`): a 6 px disc, green (`--success`) while the feed is `ok`,
  amber (`--signal`) while it is stalled (`warning`, or the tab has lost its connection to the
  server: `lightStatus`) and red while it fails, a ring while it is idle, starting or not yet
  heard from (what the server renders). Its tooltip (`lightDetail` in `widgets/light.ts`) says
  why and counts down to the status's `due_at`: "Next refresh in 1m 32s.", "Encountered a
  rate-limit from X. Expected to reset in 9m 41s.", an error and "Next attempt in 12s." It
  reads `secondClock` (`time.svelte.ts`), which ticks only while a tooltip shows. `LiveBody`
  states a stall or an error in the widget too, so neither is told by colour alone; a stall's
  end ("Expected to reset at 2:02:31 PM EST.") and the time over an error are in the reader's
  locale (12 or 24 hours) with the time zone (`formatZonedTime`). The light
  is steady, never pulsing; a change of state fades over `--motion-slow` (500 ms), the first
  shows at once. `WidgetHost` gives the frame the status its widget's body reports
  (`widgets/status.svelte.ts`). When the widget announces an arrival (a feed whose
  bell is on, see "Notifications"), the frame lights for four seconds: frame, ticks and a
  2 px top edge turn amber and the header takes a faint amber wash, on in 80 ms
  (`--motion-instant`), held 1.2 s, then off over the rest of `--motion-tally`. It is one
  element over the frame (`.widget-tally` in `app.css`, beside the card in a wrapper, since
  the card clips what it holds), and only its opacity animates: `data-lit` starts its two CSS
  animations and goes when they have ended (`widgets/tally.ts`). An arrival while it is lit
  starts the hold again, coming back on from the brightness it has, so it never flashes. A
  tab in the background lights nothing. Under reduced motion it still shows, as a state: lit
  at once, off at once after the four seconds (the one exception to `app.css`'s
  reduced-motion rule). The brand documents call it the tally; the interface never names it.
  The remove button asks first, in the header rather than a dialog: it swaps the header's
  buttons for "Remove" and Cancel (where the remove button was, and focused, so a double
  click or a second Enter backs out). Cancel, Escape, moving focus elsewhere or locking the
  dashboard cancel.
- **Widget settings.** The header's settings button replaces the widget's body with its
  settings (`widgets/WidgetSettings.svelte`, loaded on demand) instead of opening a dialog:
  the widget type's `settingsComponent` and, for feed widgets, the source, its
  configuration and, under "Display", the switches the chosen source gives the widget (its
  definition's `options`, such as X Search's "Highlight matching text"; kept in the widget's
  settings, so they change no feed). The body stays mounted underneath, hidden and `inert`, so a feed keeps its
  subscription and scroll position. A source's grouped fields are collapsible sections (shadcn `Collapsible`), each
  headed by its group and the number of its fields that are set. A config with a budget
  (`components/ConfigBudget.svelte`) shows its count, a bar and its text in a code block under
  the form, and Save is disabled over the limit; a field the server cannot read shows its
  error there before saving (`checkSourceConfig`, debounced). An editable budget's text is a
  text area: each edit (debounced) is sent as the check's `text` and the fields take the
  config that comes back, while the text area keeps what was typed until it loses focus (or
  Enter), when it shows the text the fields make. Saving first applies a pending edit. `toConfig` leaves
  out values equal to a field's default. Unlike the dashboard settings, edits apply only on Save
  (a changed source config means another feed, so it must not change per keystroke); Cancel,
  Escape or the settings button again discard them. Locking the dashboard closes the panel.
  Focus moves to the panel on open and back to the settings button on close. The title and
  icon stay in the header.
- **Widget header.** Clicking the title renames the widget in place; clicking the icon opens
  an icon picker (neither while the dashboard is locked). Both also work as drag handles: a
  press that moves more than a few pixels is a drag, not a click. The picker
  (`widgets/IconPicker.svelte`) lists Lucide icons, then emoji (Twemoji pictures through
  `emoji/Emoji.svelte`), in one scrolling list with a section each; its search matches icon
  names and emoji names and keywords, and offers any emoji typed or pasted into it (e.g. from
  the system's emoji picker), so every emoji works, not only the listed ones. Arrow keys move
  through a section's grid and across into the next. To offer more icons, add them to
  `widgets/icons.ts`; more emoji, to `WIDGET_EMOJI` in `widgets/icon-emoji.ts`.
- **List widget.** `widgets/list/` shows the list a list source keeps up to date (see
  [List sources](#list-sources); "X Trending" and the demo's trends are the ones offered): a
  shadcn `Item.Group` with one `Item` per `ListItem`, in the source's
  order, replaced whole by each list it pushes. A row has an optional avatar (`kit/Avatar`,
  initials without a picture) or square picture (`list/ListImage.svelte`: a button, "View
  picture of …", `cursor-zoom-in`, that opens it in the media viewer; an `image-off` icon and
  no button if it fails to load), a
  title (one line; with the item's `url` a link that opens in a new tab, underlined on hover) with its small picture after it, if it has one
  (`titleIcon`, a `TextIcon` outside the clipped text, so it stays when a long title is cut),
  a description (two lines of `RichSpans`: text with links, and an age that tells its date
  and time in a tooltip, where the source gave its time) and actions (outline buttons,
  links that open in a new tab, at most three). `shownRows` (`list.ts`) skips items without an id or anything
  to show and repeated ids, puts the texts on one line (a description's spans too: blocks
  become their plain text), cuts them and drops unsafe URLs (pictures may be `http(s)`, image
  `data:` URLs or server paths; actions, the title's link and the description's links
  `http(s)`). The viewer shows a row's picture alone (`rowPicture`: described by its `alt`,
  else by the row's title), with the row's `url` for Copy link; avatars do not open. In a
  list narrower than 18rem (a container query) the actions take a line of their own below the
  text. Rows skip rendering off screen (`content-visibility: auto`). Loading, empty, failing
  and "doesn't provide a list" (a feed source) states show like the feed's. Rows are plain
  `xs` Items (24 px media, `xs` buttons), with no option to change that. Its one setting is
  how many items show (`limit`, the first of the list; a slider from 1 to `MAX_LIMIT`, 50,
  whose last position, "All", is `null`, the default). With the
  dashboard's "Animate New Items" on, a row that is in both the old list and the new one
  slides from its old place to its new one (`animate:flip` on a wrapper around each `Item`,
  transforms only) over the dashboard's `arrival_ms`; never under reduced motion.
- **Feed widget.**
  - The list scrolls in a shadcn `ScrollArea`; its viewport (`viewportRef`) is the scroll
    container the code below observes.
  - New items arrive at the top. If you have scrolled down, they are inserted above the
    viewport without moving what you are reading (native scroll anchoring, with a manual
    fallback), and an "N new" pill counts those not yet scrolled into view. The store is
    held meanwhile, so it does not trim the rows being read.
  - On a locked dashboard, where the header drags nothing, a click on it (anywhere but its
    buttons) scrolls the feed back to the top, on phones too; the pointer shows it can
    (`cursor-pointer`) only while the feed is scrolled down. The body tells its frame how with
    `reportJumpToTop` (`widgets/status.svelte.ts`), which any widget type that scrolls can call.
  - The dashboard setting "Animate New Items" (see below) slides items in when they arrive
    above items already shown (the row goes in at its full height and fades in, while the
    whole list starts that far up and slides down: one transform on the list, added to any
    slide still running, where growing the row laid out and painted the list on every frame,
    about 150 ms of work an arrival), and cascades in the first page's rows that fill a view
    (staggered fade and offset: transform and opacity only, no layout). Rows further down
    the first page, older pages, rows the server rendered (`serverRows`: Svelte plays the
    intros on them as it hydrates) and reduced motion never animate.
  - Older items load as you near the bottom.
  - Each store keeps at most 1000 items in memory.
  - Only rows near the viewport render (`widgets/feed/FeedRow.svelte`): one
    IntersectionObserver per list (`proximity.ts`) mounts a row's item component within 1.5
    viewport heights and unmounts it beyond that, leaving an empty box of the row's last
    height (or the list's average row height before it has rendered). Offscreen rows
    therefore cost no components, tooltips or clock updates. At the top, the rows that fit
    a view render at once, so the first page and live arrivals never flash empty. The server
    renders (and the browser hydrates) only the rows that fill the widget's share of the
    window (the whole of it in the phone's deck) if each is as short as the source's items get
    (its definition's `rowHeight`: 110 px for posts, `POST_ROW_HEIGHT`; 64 px without one), going by
    the window's height as the browser last saved it (`dashboard.initialView`, from the
    `view_height` cookie; 1080 px before the first visit); the rest render once the page runs. In the phone's deck only the feeds on the first two pages render
    rows at first; another renders its rows once its page is reached (see "Phones"). A row holding focus or the text selection stays rendered. Find-in-page only sees rendered rows.
  - Of the rows rendered, only those in view are drawn, and those within a quarter of the
    viewport of it (`Proximity.observeDrawn`), so that a scroll finds them drawn. The rest are fully transparent, which
    the browser does not paint, and keep their height and their place in the tab order. A row's
    content knows (`useRowView().drawn`, `kit/row-view.ts`): out of view no count rolls and no
    animated image plays. Anything new that moves in a post must ask it. On a screen of 2 device
    pixels or more to a CSS pixel this left out 4 in 10 of the runs of text painted; at 1 the browser had left
    the same rows out by itself. `content-visibility: auto` is no substitute: Chromium went on
    drawing every rendered row, over 1300 px out of view.
  - On reconnect or `resync` the store pages from the newest item until it reaches the items
    it already holds, so the list has no hole. More than 1000 behind, it starts over from
    the newest. Pushed updates to items older than the loaded window are dropped; paging
    fetches them later. An item that a reload (or a push) brings back as it is held keeps its
    object (`mergeItems` compares the payloads), so the rows showing it do not render again;
    likewise a list store keeps its list when the one loaded has the same `updated_at`.
  - A failed "load older" request shows a Retry button instead of retrying on its own.
  - **Threads.** Posts one author wrote one after another, each a reply to the last, show as
    one post, in a feed of a source whose definition says `threads` (the demo, X Search, X
    Home; there is no setting). `threadOrder` (`kit/thread.ts`, pure) finds them in the
    store's items, newest first: an item continues the one after it (the next older) when
    its `reply.url` is that item's `url`, both have the same author (by handle in any case,
    else by profile link, never by name) and neither is a repost (`continues`). A thread is
    a run of such items next to each other. Anything else between two posts ends it there:
    another author's post, the author's own post that is no reply, a reply to an earlier
    post of the thread; what the author replies after that is a post of its own, with its
    "Replying to" line. It is all read from the payloads, so nothing is stored for it. The
    list shows `threadOrder`'s `items`: the store's item objects (so a row whose item is
    unchanged does not render again), each thread turned around to read from its first post
    down, with each threaded post's place by id (`places`: `start`, `middle`, `end`). It
    stays one `<li>` a post, keyed by id, so everything kept per row holds: the context
    menu copies that post's link and text, explicit media and translations are that post's,
    rows mount near the viewport, and arrivals are announced and counted one by one. The
    rule under a row (`border-b`, in place of the list's `divide-y`) is left out under a
    `start` and a `middle` row. `Post` lays out by `thread`: a post that follows another
    (`middle`, `end`) has no "Replying to" line, no avatar and no author line (its author's
    name stays for screen readers), its content keeps the text's column, and its age (the
    link to it, the keyboard's way there) and its translation button stand at the end of its
    metrics' row, which it has even without a count; where that row is too narrow, they go
    under it. A thread's posts stand 12 px apart, where two posts stand 24 (`pb-1.5` under
    one that is followed, `pt-1.5` over one that follows). The first post is as any post,
    and keeps its "Replying to" line when it answers something not shown before it. Each
    post takes the hover fill and opens its own link. A reply that goes on a thread arrives
    while the thread is the newest thing in the feed (anything newer would have ended it),
    so it comes in at the thread's foot, under its earlier posts: `arrive` slides the list
    down as for any arrival and gives the rows above it, and the row itself, the opposite
    slide, so only the rows below move while it fades in (at most `MAX_HELD_ROWS`, 30, rows
    above; further down a row comes in without a slide). A thread that a page of the feed
    ends in shows the part loaded, its first loaded post with its "Replying to" line; the
    older posts join above it when their page loads, and no row is made anew.
  - **Search highlights.** With "Highlight matching text" on (the widget's
    `settings.highlight_matches`, an option of the X Search source, off by default), the
    words its feed's search found each post by (`Feed.match_terms`) are marked in the post's
    text and its author's name and `@handle` (X finds posts by those too), and the same of a
    quoted post and of the post inside that one: not in link previews, polls, code or the "Replying to" and "Reposted by"
    lines. `FeedWidget`
    reads the source's options once (`sourceOptions`) and every row passes them and the feed
    to the item renderer; `termMatcher` (`kit/match.ts`) makes one RegExp for a list of terms
    and keeps it, so the rows of a feed share it. A term is found in any case and as whole
    words only (`rust` in "Rust!" and "#rust", not in "trust"; anywhere in writing without
    spaces, such as Japanese), a phrase with any whitespace or a dash between its words
    ("open-source"), the longest term first. `markMatches` matches a paragraph's text as one,
    so a phrase is found across a link, and cuts its spans at the edges of each match
    (`ShownSpan.match`), which `RichSpans` shows as a `kit/Mark.svelte`, the one place the
    look is set: a `<mark>` with a blue fill (`bg-info/40`) under `foreground` text, without
    padding, so rows are laid out the same with the switch on or off. A name is cut the same
    way (`markText`). A handle's words are written together, so it has rules of its own
    (`markHandle`; the matcher's second RegExp, `handles`, made by `handlePattern`): a term of
    three letters or more is found anywhere in it (`rust` in "@rustlang" and "@the_rust_dev",
    and in "@trusty" too, since nothing tells where a word ends there), a phrase with its words
    run together or joined by `_` ("@OpenSource", "@open_source"), a shorter term (`ai`) and an
    `@mention` as the whole handle only, and a `#hashtag` or `$cashtag` never. Both are shown by
    `kit/MarkedText.svelte` (its `handle` says which), which `Post` and
    `QuotedPost` use only when they have a matcher. X matches more than a post shows (other
    forms of a word, accents, link addresses), so a post may have no mark; a search of
    filters alone marks nothing.
  - **Context menu.** Right-clicking a post (or the context menu key, or a long press on a
    touch screen) opens Overlord's menu instead of the browser's (`widgets/feed/PostMenu.svelte`,
    a shadcn `ContextMenu`): "Copy post link" (the payload's `url`, `link` or `href`, if
    `http(s)`) and "Copy post text" (the text it shows: its translation while that shows, see
    "Translations", else its `body`, `text`, `content`, `summary` or `description`
    as plain text, paragraphs apart; `postCopy` in `post-menu.ts`), each disabled without one,
    with a toast saying whether it worked. A source whose items are not posts names what an
    item's link is to (its definition's `linkTo`): the menu then has "Copy repository link"
    alone, or profile, issue, pull request or release, as `github_activity`'s does. One menu serves
    the list: the `<ol>` is its trigger, and the row under the pointer (`rowIdAt`, read in the capture phase) is the post it copies.
    On a link in the post (any `a[href]`: a link, mention or hashtag in its text, a person's
    name, someone tagged in its media, its timestamp, a link preview), on a picture or video (a
    gallery's, a poll's, an avatar; not an emoji) and outside a row the browser's menu shows, so
    a link opens in a new tab and media is copied and saved from there. That menu is of the
    element under the pointer, so a right press on a box of media hands the pointer to its
    `<img>` or `<video>` past whatever covers it until the menu has opened (`nativeMenu` in
    `kit/native-menu.ts`, on every `AnimatedImage`'s box and video tile, in the previews, the
    viewer and the mini player too). With the keyboard's menu key or a long press, a video's tile has the post's
    menu. Keep it one per list, never one per row. The menu
    takes focus as it opens and gives it back where it was when it closes.
  - **Notifications.** The header's bell (`widgets/feed/NotifyButton.svelte`, the type's
    `headerAction`) opens a menu of three modes, stored as the widget's `settings.notify`
    (`notifications/mode.ts`): `off` (the default), `sound` (a chime: one sine tone, 1200 Hz, sounded
    twice in about 200 ms, `CHIME`; made with the Web Audio API in `notifications/sound.ts`, no
    file) and `on` (a desktop
    notification through the browser's Notification API). The icon shows the mode
    (`bell-off`, `volume-2`, `bell-ring`). Picking "Sound only" plays the chime; picking
    "Desktop notification" asks the browser's permission in that click and is refused, with a
    toast, without it. The menu disables it (and says why) when the permission is denied, the
    browser has no Notification API or the page is not a secure context (plain HTTP to a LAN
    address). With `on` saved but no permission in this browser (set on another device), the
    bell is `bell-minus`, grey like a bell that is off (told by its shape: no colour marks
    it), and the menu offers to ask. Being a widget setting, the
    mode applies in every tab and on every device showing the dashboard.
  - What counts as new: `FeedStore.onArrival` reports the items a live `items` push adds to
    the list (not updates of items it holds, not items older than its window, not items a
    reload brings in after a reconnect or `resync`, nothing before the first page loads). What
    a source brings first after nobody watched its feed comes as `resync`, so opening the
    dashboard announces nothing.
    `FeedWidget` lights its frame for them (`frameLighter` in `widgets/status.svelte.ts`; see
    "Widget frame") and passes them to `notifier` (`notifications/notifier.svelte.ts`), which
    announces the reports of one task together: one chime for all feeds, one notification
    per feed (tagged by feed, so a newer one replaces it; its title is "Dashboard · Widget",
    `notificationTitle`; its text
    the newest item's author and text, `notifications/summary.ts`, with a count when several
    arrived; its icon the author's avatar when that is `http(s)`, else Overlord's own,
    `/app-icon-192.png`). Notifications are shown by the service worker (`src/service-worker/`,
    `registration.showNotification`), which focuses a window of the app (or opens one) when one
    is clicked; before it is active, by `new Notification`, whose click focuses the tab. Widgets sharing a feed announce each item once, in the
    strongest of their modes, and the tabs of one browser announce it once (`claim`: the first
    tab to take a Web Lock named for the batch); the frame lights in every tab that is
    visible, whichever announces. Browsers keep audio suspended until the page
    is first pressed or typed into (`unlockAudio`), so a sound mode is silent until then.
- **Galleries.** `sources/kit/Gallery.svelte` shows an item's pictures and videos (1 to 20).
  One item keeps its own aspect (between 1:2 and 3:1, cropped beyond); 2 to 6 fill a 16:9 grid
  (side by side, one tall and two stacked, 2x2, two over three, 3x2), and past six the last
  tile counts the rest ("+N"). Galleries are at most 24rem tall; a narrower aspect makes them
  narrower. Their size comes from the payload, never from the loaded media, so rows keep
  their height. Hovering a tile shows its item's alt text in a tooltip (none without one); the
  "+N" tile's says what it stands for ("3 more images", "3 more: 2 images and 1 video").
  Nothing of a picture answers the pointer but the cursor: no opacity and no transition on the
  `<img>` (a poll's picture likewise). A tile once faded to 90% on hover, which dimmed a
  post's media and, while it faded, had the browser draw the picture on a layer of its own,
  scaled by the GPU instead of resampled: about 60% of a tile's pixels changed for the length
  of the fade.
  A picture tile (and the "+N" tile) opens the media viewer at that item. A gallery of one
  video of sound alone (`audio`) is a row 3rem high instead, there being no picture. A tile
  whose item is explicit is blurred until clicked (see "Explicit media").
- **Explicit media.** A picture or video whose payload says `explicit` (`FeedImage.explicit`,
  `FeedVideo.explicit`; each item of a gallery for itself) shows blurred under the word
  "Explicit" until it is clicked, in galleries and in the media viewer, while the dashboard's
  "Blur Explicit Media" (`dashboards.blur_explicit`, on by default; a switch in "Dashboard
  Settings", applied at once and reverted if the save fails, like the others) is on. Off,
  nothing is blurred. `concealed(item, blur, revealed)` (`kit/explicit.svelte.ts`) is the one
  test. What has been revealed is a `RevealedMedia`: URLs in memory, never stored, so loading
  the page again hides everything. It is kept per widget and, within it, per item:
  `WidgetHost` provides one for its widget (`provideRevealed`), `FeedRow` narrows it to its
  item's (`provideRevealedOf(item.id)`), and a gallery reads it as it is created
  (`useRevealed`; one of its own outside a widget). So a reveal is of the picture clicked,
  where it was clicked: the same post in another widget, sharing the feed or not, stays
  hidden, and so does another post with the same picture, while the row that scrolls away and
  comes back (its item component unmounted meanwhile) still shows it. `Gallery` hands its
  `RevealedMedia` to the viewer (`mediaViewer.show(media, index, { revealed })`), which hides
  what the gallery hides and reveals for both. The blur is `explicit-veil` (`app.css`): a
  `filter: blur()` on the picture, poster or video itself, of 8% of the shorter side of the
  box it shows in (`VEIL_SHARE`), so no shape reads at any size. In a tile that is `8cqmin`
  (the tile is `explicit-box`, a size container, in place of its `@container`; the media is
  also `scale-140`, so the tile clips the blur's soft edge); the viewer sets the radius in
  pixels (`--explicit-blur`, `veilRadius` of the item's fitted size). Never a
  `backdrop-filter` (see "Performance"): scrolling a feed of hidden tiles measured the same
  as with the blur off. The word is `kit/ExplicitLabel.svelte` (`type-label` on the fill of a
  tile's badges; `aria-hidden`, the control under it carries the name). Nothing animates.
  - **Tiles.** A hidden picture tile's first click (or Enter or Space; it stays a button,
    named "Reveal explicit image 2 of 4", `revealLabel` in `kit/gallery.ts`) reveals it and
    does nothing else; the next opens the viewer. Hidden, its animation does not play and its
    badge and tooltip are off. A hidden video tile shows the word in place of the play
    button (its length badge stays): the first click reveals it and plays nothing
    (`GalleryVideo`'s `concealed` and `onreveal`). The "+N" tile is blurred under its count
    without the word, and a click opens the viewer, where the item is still hidden. A video
    of sound alone has no picture to blur, so its flag is ignored.
  - **Hiding again.** A tile whose item shows only because it was revealed (`hideable`, there
    or in the viewer, so the "+N" tile too) has a small button at its top right
    (`kit/HideButton.svelte`: lucide's `eye-off` on the fill of the tile's badges, 20 px, 16 in
    a tile narrower than 5rem; its tooltip "Hide image", its name "Hide explicit image 2 of 4",
    `hideLabel`). It shows all along and not on hover, so a touch screen has it. A click on it
    hides the item again (`RevealedMedia.hide`) and does nothing else: the tile is as before
    it was revealed, and a video or an animation playing there pauses, in the mini player too.
    The button goes with that; the keyboard's focus then moves to the tile. There is none
    while the dashboard blurs nothing, over media that failed to load, nor in the viewer.
  - **The viewer.** A hidden item is blurred (`ZoomableImage` and `ViewerVideo` take
    `concealed` and `onreveal`) and a click on it reveals it in place of zooming or playing;
    the wheel and a pinch do nothing meanwhile. A hidden video does not start by itself;
    revealing it starts it. Over the item lies a button of its size ("Reveal explicit
    image", `data-reveal`), the keyboard's and a screen reader's way: it takes no pointer
    events, so clicks and swipes reach the item under it. Space, K or Enter (off a button)
    reveal too. Hidden, a video's controls and an animation's are out of the panel, and
    thumbnails of hidden items are blurred. Download, Save frame and Copy link are as ever.
  - Not covered: a poll option's picture (`optionImage` drops the flag), a link preview's
    cover and avatars are never blurred. `brand/style-guide.md` forbids a filter on a post's
    media and a label inside a post; this is its one stated exception ("Explicit media"
    there).
- **Translations.** A post whose payload has a `translation` (a `FeedTranslation`: X's own
  translation of the post into English, or the demo's) shows it in place of its text, and so
  does each quoted post that has one, while the dashboard's "Translate Posts"
  (`dashboards.translate_posts`, on by default; a switch in "Dashboard Settings", applied at
  once and reverted if the save fails, like the others) is on. Off, every post shows as it
  was written, nothing has a button and X is asked for no translation. On, a post that came with a translation, of its own text or
  of a quoted post's (`postTranslations`, `kit/post.ts`), has a button at the end of its
  author line (`kit/TranslateButton.svelte`: a ghost icon button, lucide's `languages`, in
  `text-muted-foreground`; `Post` and `GenericItem` show it) that switches that post between
  the two, its own text and its quoted posts' together; a post that came with none has no
  button. Its name is what a press shows, "Show original" or "Show translation", and its
  tooltip says the rest (`translateHint`, `kit/translation.ts`): "Translated from Japanese ·
  Show original" while the translations show (`translationLabel`: every language of the
  post's texts once, "Translated from Japanese and German"; "Translated" alone when none is
  named), "Show translation" otherwise. Nothing else in the post says it is translated: no
  line under the text, and the button looks the same either way. Being a button, a click on
  it does not open the post.
  - **The choice.** `kit/translated.svelte.ts` keeps it, as `explicit.svelte.ts` keeps what
    was revealed: per widget (`ShownTranslations`, which `WidgetHost` provides with
    `provideTranslations`) and, within it, per item (`FeedRow` narrows it to its item's,
    `provideTranslationOf(item.id)`), in memory alone. `shows(item)` is true while the dashboard translates posts, unless the post was switched; so the same post in another widget is left alone,
    a row that scrolls away and comes back shows what it showed, and loading the page again
    forgets it. Turning the dashboard's setting off forgets what was switched
    (`settle`, from an effect of the widget's: `following`), and `offered` is then false, which hides
    the button. A post, its texts and its button
    read it with `useTranslation()` as they are created; outside a feed row that makes one
    of the caller's own, which what is rendered inside it shares (so `Post` and
    `GenericItem` call it).
  - **The text.** `kit/PostText.svelte` is the text of a post and of a quoted post (`Post`,
    `QuotedPost` and `GenericItem` use it where they had `RichText`): the translation while
    the post shows its translations, else the text. What shows says what language it is in
    (`lang`: `en` for a translation, the source's code for the original), so screen readers
    pronounce it and CJK text takes its own glyphs. `feedTranslation`
    (`kit/translation.ts`) reads the field: none without text, the text cut like the one it
    stands in for, and the language named in English by one module-level
    `Intl.DisplayNames` (`languageName`; none for a code that is no tag, names no language,
    such as `und`, or is unknown to the browser). `shownPost` and `feedQuote` keep a
    translation only beside a text. Search highlights mark whichever text shows.
  - **Copying.** "Copy post text" copies the text the post shows when the entry is picked:
    `PostMenu` asks the widget's `ShownTranslations` (`useTranslations`) which that is and
    `postCopy(item, translated)` takes the payload's `translation` in the text's place.
    Notifications use the text as written.
  - Only a post's text and its quoted posts' are translated: names, polls, link previews,
    articles and notes are not.
- **Edited posts.** A post whose payload has an `edit_history` (`http(s)`: the page of its
  versions; X's posts that were edited have one) has a pencil at the end of its author line, before
  the translation button (`kit/EditHistoryLink.svelte`): a ghost icon button like the one that
  ends a "Replying to" line, right under that one where the post has both, which opens the
  history in a new tab. Its tooltip, "Edited", is what says the post was edited (its name for a
  screen reader is "Edited, open edit history"). A post that follows another of its thread has it at the end of its metrics' row. Quoted
  posts and parent post previews show none.
- **Deleted posts.** A post whose payload says `deleted` (X's, once X no longer has it) stays in
  the feed as it was, with a 2 px `destructive` border at its start (taken from its padding, so
  its content does not move) and a trash can (`kit/DeletedMark.svelte`: lucide's `trash-2`,
  12 px in `text-muted-foreground`, as the icon of a "Replying to" line) at the end of its author
  line, before the pencil; its tooltip is "Deleted". It is no link. In a thread each post has its
  own, the trash can of one that follows another at the end of its metrics' row. Quoted posts and
  parent post previews show none.
- **Formatted text.** `sources/kit/RichText.svelte` renders a `FeedText`'s blocks (`space-y-2`):
  paragraphs (line breaks kept), headings as `<h3>` to `<h6>` (widget titles are `<h2>`;
  levels 1 and 2 are 1.25em and 1.125em, the rest the text's size, all semibold, relative so
  they stay small in a quoted post), lists (`ul`/`ol` with `start`; bullets disc, circle, then
  square by depth; muted markers), block quotes (a muted rule at the start, muted text) and code
  blocks (`kit/CodeBlock.svelte`: `bg-muted`, a header with the language and a copy button,
  `whitespace-pre`, scrolling sideways and past 20rem down; focusable so the keyboard can
  scroll them). A code block whose `language` lowlight knows (highlight.js's `common` set of
  37 languages, by name or alias in any case: `rust`, `ts`, `sh`, ...) is syntax highlighted
  (`kit/highlight.ts`). lowlight returns a syntax tree, not HTML: `flatten` turns it into text
  tokens, each with the classes of its highlight.js scope (`SCOPES`: the theme's
  `text-syntax-*` colours from `app.css`, italic comments), so nothing is injected with
  `{@html}`. lowlight is a chunk of its own (about 50 KB gzipped), loaded with `import()` when
  the first code block with a language mounts; the code shows plain until then, with the same
  text and size. Results are cached (200 blocks), so rows that scroll back into view are not
  highlighted again. Code without a language, in an unknown one or longer than
  `MAX_HIGHLIGHT` (20,000 characters) stays plain; there is no language detection. The copy button shows a check mark for 2 s (announced to screen readers) or
  a toast if copying fails; `copyText` (`kit/clipboard.ts`) uses the Clipboard API in a secure
  context and otherwise (plain HTTP on a LAN address) copies a hidden text area's selection. `sources/kit/RichSpans.svelte` renders a paragraph's or heading's spans inline:
  each span becomes one element for its strongest mark (`<code>`, `<strong>`, `<em>`, `<s>`,
  `<u>`, in that order) with its other marks as classes, so marks combine freely (underline and
  strikethrough share one `text-decoration-line`). Bold is `font-semibold`; inline code is
  monospace on `bg-muted`; a link is an `<a>` (new tab, `noopener noreferrer`) around it, in
  `text-info` and underlined only while pointed at, in a post's text and a list row's
  description alike. A span that states a time (`time`)
  is a `<time datetime>` in a `SimpleTooltip` that tells the date and time (`formatDateTime`,
  as a post's timestamp does); it looks like the text around it and is no tab stop, and a
  link goes around it. A span with a picture (`icon`) has it after its text, inside its link
  (`kit/TextIcon.svelte`: 1.2em, like an emoji, `alt=""`), in one unbroken piece with the text's
  last character, so the two are never on different lines while a long hashtag still wraps. It
  goes when the shared clock reaches its `until`, and for good once it fails to load. A search
  highlight that cuts the span leaves it on the last piece, and a text cut inside the span
  drops it. The template has whitespace
  only at the edges of blocks and tags, which Svelte drops: between two it would show between spans. `feedText` (`kit/rich-text.ts`)
  reads a string or spans as one paragraph and an array whose entries have a `type` as blocks;
  it drops empty spans and blocks, unknown block types, marks that are not `true`,
  links that are neither `http(s)` nor `mailto:` and an address alone, a `time` that is no date, an `icon` whose address is unsafe or whose end is no date (`shownIcon`) and lists and block quotes nested deeper than `MAX_NESTING` (4, counted
  together), rounds heading levels into 1 to 6, joins adjacent spans of the same format, trims
  each paragraph, heading and item (code keeps its indentation) and can cut the whole to a
  length (quoted posts: `MAX_QUOTE_TEXT`), ending it with an ellipsis where it overruns.
- **Notes.** `sources/kit/Note.svelte` shows an item's `note` below it as a shadcn `Alert`:
  `default` for `info`, `warning` (a variant added to `ui/alert`, in the `warning` colour) or
  `destructive`, each with its icon, the title in bold above the text. It has `role="note"`
  instead of the alert's `alert`, so screen readers do not announce every row as it renders.
- **Tagged people.** `sources/kit/TaggedPeople.svelte` names the people tagged in a post's
  media (its `tagged`) in one quiet line right below the gallery, above its disclosures: a
  12 px icon (`user-round`, `users-round` for several), then a list named "Tagged in media" in
  `text-xs text-muted-foreground`, the names a comma apart (all of them: a long line wraps),
  each a link to their profile (new tab) where they have one, underlined on hover. Someone
  without a name is named by `@handle`. A quoted post shows its own inside its card. The line
  is of the whole gallery: it does not say who is in which picture, and the media viewer does
  not show it.
- **Disclosures.** `sources/kit/Disclosures.svelte` shows what is disclosed about a post
  ("Made with AI") as one quiet line below its text and gallery, before its poll, cards and
  quoted post, so that it reads as the post's own: a list named "Disclosures" in `text-xs
  text-muted-foreground`, each entry a 12 px icon by its kind (`sparkles` for AI, `handshake`
  for paid, `info` otherwise) and its label. A quoted post shows its own inside its card. It
  takes no colour, has no switch, and is no control: a click on it opens the post.
- **Reply and repost context.** `sources/kit/PostContext.svelte` shows an item's `repost` and
  `reply` as one line each above it ("Reposted by" first), a borderless shadcn `Item`
  (`size="xs"`): "Replying to Ada Byte", "Reposted by Ada Byte and 2 others" (named by display
  name, else by `@handle`; truncated to one line), up to three overlapping 16 px avatars at the left (a mask cuts
  the gap between them, so it works on any background) and an icon at the right:
  `corner-left-up` for the parent post, `repeat-2` (the repost metric's) for a repost. It lines
  up with a post (`kit/Post.svelte`: a 36 px avatar column, then `gap-3`): the avatars
  centre under the post's avatar and the text starts under the author's name. The person named
  links to their profile (`FeedUser.url`, new tab); each avatar picture opens in the media viewer
  (`ViewableAvatar`, as a post author's does). The line is not an `<a>`, so that link can
  sit in it: with the line's own `url`, a click elsewhere on it opens that (`postLink`, so not
  the post below it; `hover:bg-muted`), and the icon becomes a ghost icon button linking there
  ("Open parent post", "Open repost"), the keyboard's way to it. Resting on a reply's line
  previews the parent post (see "Parent post previews"). GitHub's activity has a line of a third
  kind over a fork, "Forked from engines/loom", which names a repository in a person's place and
  previews nothing ("Open original repository").
- **Quoted posts.** `sources/kit/QuotedPost.svelte` shows an item's `quote` as a bordered card
  (`rounded-lg border-border`, an `<article>` named "Quoted post by …") inside the item, below
  its text and gallery and above its metrics and note: a 20 px avatar, the author's name and
  `@handle`, the quoted post's age (`Timestamp`), its text in `text-sm` and its gallery
  (`Gallery`, with the viewer and players as usual). With a `url`, a ghost icon button at the
  top right ("Open quoted post", `arrow-up-right`) opens it in a new tab, and so does a click on
  the card outside its links and controls (`postLink`; the card is not an `<a>`, since its
  gallery tiles are buttons). With the author's `url`, their name and handle link to it. A quote
  with a `title` (a long-form post: an X Article) is an `<article>` named "Article by …": its
  gallery (the cover) first, then the title (semibold, at most two lines), then its text clipped
  to six lines (`line-clamp-6` across its blocks, so the last line shown ends with an ellipsis).
  When its author is the item's own (`postAuthor`, compared by `sameUser` in `kit/quote.ts`: by
  handle in any case, else by profile link, never by name), it has no author line (no avatar,
  name, handle or age; the post around it names them), and its title links to it (with a `url`)
  as the keyboard's way there in place of the button ("Open article"). An
  unavailable quote shows `kit/UnavailableQuote.svelte` instead, its empty state: a shadcn
  `Item` (`variant="outline"`, `size="sm"`, dashed `rounded-lg` border) with an icon by reason
  (`message-square-off`, `trash-2` deleted, `lock` private, `ban` blocked), "Quoted post
  unavailable" in muted text and the reason below it (`UNAVAILABLE_REASON` in `kit/quote.ts`;
  none for `unknown`). With a `url` the whole Item is an `<a>` to it (new tab), with an
  `arrow-up-right` at the right. The post a quoted post quotes in turn (`ShownQuotedPost.quote`;
  `feedQuote` reads one, and nothing inside it) shows at the foot of the card, below its text
  and gallery, laid out by the same snippet (`quoted`) but smaller: no box, a rule at its start
  (`border-s-2 border-muted-foreground/40`, a block quote's), a 16 px avatar and its text
  clipped to three lines (`line-clamp-3`); its gallery, its button and an unavailable one's
  `UnavailableQuote` are as in the card. It is an `<article>` named like the card, inside the
  card's. With a `url` it opens its own post (`postLink`) and takes the hover fill, which the
  card then leaves (`hover:not-has-[[data-post-link]:hover]`). A quote with a `kind` (its
  `form` once read: `broadcast` or `space`) is laid out as the article is, its video where
  the cover is, and takes its nouns from `quoteNouns` (`kit/quote.ts`): "Broadcast by …" and
  "Open broadcast", "Space by …" and "Open Space".
- **Link previews.** `sources/kit/LinkPreview.svelte` shows an item's `link_preview` inside it,
  below its text and gallery and above a quoted post: a shadcn `Item` (`variant="outline"`,
  `size="sm"`, `rounded-lg`) rendered as an `<a>` to the page (new tab, `noopener noreferrer`;
  being a link, a click on it opens the page, not the post, and the keyboard reaches it). Its
  `Item.Header` holds the picture (decorative, `alt=""`), at its own aspect between 4:3 and 3:1
  (1200:630 without a size), at most 16rem tall and cropped to fit, on `bg-muted` (an
  `image-off` icon if it fails to load), so the row's height never depends on the loaded
  picture. Its `Item.Content` holds the site (`text-xs`, muted, one line), the title
  (`Item.Title`, two lines, underlined while the card is hovered) and the description
  (`Item.Description`, two lines). An animated picture plays only when the dashboard autoplays
  animations and the system does not ask for reduced motion (`AnimatedImage`); it has no
  play button, since the whole card is a link.
- **Poll results.** `sources/kit/PollResults.svelte` shows an item's `poll` inside it, below its
  text and gallery and above a link preview (a `<section>` named "Poll results"): one row per
  option (`rounded-md`, `bg-muted/60`) whose bar fills to its share, with the emoji and label,
  the votes (compact, hidden in a container narrower than 16rem; screen readers always hear
  the full count) and the percentage. The leading options (most votes, ties included) have a
  `bg-primary/20` bar, a bold label and their percentage in `foreground`, the rest
  `bg-muted-foreground/15`; once voting has ended
  they also get a `circle-check`. When a row is too narrow for the label beside the numbers,
  the numbers wrap below it. Below the rows: the total ("1,234 votes", only when the source
  gives it) and when voting ends ("Ends in 3 hours", "Ended 2 days ago", `pollTiming`; the date
  in a tooltip), kept current by the shared clock. The bar fills with `clip-path`, not `width`,
  so updated counts ease (500 ms, none under reduced motion) without layout, and the votes and
  their total roll (see "Rolling counts"). An option with a
  picture (`image`) has it as a thumbnail before its bar (`kit/PollPicture.svelte`: 40 px
  square, `rounded-md`, cropped to fit, on `bg-muted`, its size from its classes and never
  from the loaded picture): a button ("View picture of Tabs", `cursor-zoom-in`) that opens the
  media viewer on the poll's pictures (`ShownPoll.images`, in the options' order, each
  described by its `alt`, else by its option's label), at that option's, with the post's link
  for Copy link (`PollResults`' `postUrl`). Being a button, it does not open the post. In a
  poll with a picture the rows are 40 px high, and an option without one keeps an empty box in
  its place, so the bars line up. A picture that fails to load is an `image-off` icon and no
  button; an animated one plays only when the dashboard autoplays animations and the system
  does not ask for reduced motion, as a link preview's does. Thumbnails have no tooltip.
- **Stock cards.** `sources/kit/StockCard.svelte` shows an item's `stock` inside it, below its
  text, gallery and poll and above a link preview: a shadcn `Item` (`variant="outline"`,
  `size="sm"`, `rounded-lg`) with the asset's logo (`Item.Media`, 32 px; the symbol's first
  character on `bg-muted` without one, or once it fails to load), its name (`Item.Title`, one
  line, underlined while the card is hovered) and its ticker (`text-xs`, muted). The logo is a
  button that opens it alone in the media viewer ("View logo of Lumina Robotics",
  `cursor-zoom-in`; the character that stands in for one is none), so the card is not an `<a>`:
  with a `url` its name is the link to it, the keyboard's way there, and a click elsewhere on the
  card opens it too (`postLink`, new tab), not the post. A stock that names a resolver
  (`quotes`) also shows what the asset
  trades at: at the right the price (`type-figure`, `foreground`; `formatPrice` in
  `kit/stock.ts`: two decimals, or the digits that tell a price under 1) over the day's change
  (`type-figure`, muted, always with its sign: `formatChange`), and below them, across the
  card (`Item.Footer`), a chart of the day's prices, 36 px high. Only the first asset a post
  names shows, and X's own card's background picture and "Trade on E*TRADE" button are left
  out.
  - **The price.** `kit/stock-quotes.svelte.ts` (`stockQuotes`) keeps one `WatchedQuote` per
    resolver and symbol, shared by every card naming the asset. A card watches it while it is
    mounted (a feed mounts rows near the viewport only), which asks
    `GET /stocks/<resolver>/<symbol>` (`api.stockQuote`) unless the answer it has is fresh,
    and again once that is 5 minutes old (`QUOTE_FRESH_MS`, as long as the server keeps X's;
    looked at once a minute, and not while the tab is hidden). A 404 leaves the card without
    a price. A 503 or a request that failed leaves what the card shows and waits as long as
    the server said (`Retry-After`, an `ApiError`'s `retryAfterMs`; a minute where it said
    nothing; 15 s at least, 15 minutes at most). Nothing is asked while the server renders
    the page. At most 200 assets are remembered, those no card shows forgotten first.
    `stockQuote` (`kit/stock.ts`) reads an answer: one that tells nothing is none, fewer than
    two prices make no chart, and which way the day went (`tone`) is the change's sign, else
    the chart's ends.
  - **The chart.** `kit/StockChart.svelte` is shadcn-svelte's Chart (`ui/chart`:
    `Chart.Container` around LayerChart's `AreaChart`) with its axes, grid, rule, legend,
    highlight and tooltip off: one 1.5 px line over a fill of its colour at 12%, drawn from
    the day's low to its high (a price has no zero to stand on). The colour is a role, set on
    the container as `--color-price` (so no `<style>` is written per card): `success` for a
    day up, `destructive` for a day down, `muted-foreground` for a flat one. It is the one
    place the card is coloured. The change's text stays muted, since `success` is 3.30
    against a widget on the light theme, enough for a graphic and not for text, and its sign
    says which way, so nothing is told by colour alone. The card takes no fill
    of its own when hovered: on `muted` the light theme's
    `success` line would be 2.89. The chart is still, takes no pointer events and is
    `aria-hidden`: the figures say what it shows. It is told its size (`bind:clientWidth`)
    instead of reading the layout as it mounts, and the prices go to it with its series, not
    as `data`, which LayerChart would write on its element as an attribute. LayerChart is a
    download of its own, loaded with `import()` when the first card has prices to draw
    (`kit/stock-chart.svelte.ts`) and never on a dashboard whose posts name no asset: 16
    scripts, 416 KB (110 KB as sent, brotli). The first chart drew 87 ms after its prices
    came, with no long task, when measured on 2026-12-22.
  - **Loading.** While the first answer is awaited, and in the server's page, shadcn
    `Skeleton`s hold the figures' and the chart's places (`animate-none`: nothing in a post
    pulses), so the row is as tall as it will be (the card is 103 px); a card whose asset
    turns out to have no price becomes the asset alone (57 px).
  - **The switch.** The sources whose posts may name an asset (`x_search`, `x_home`, the
    demo) give each widget "Show stock cards" (`stock_cards`, on by default: `STOCK_CARDS`,
    `kit/stock-option.ts`), which their renderers pass to `Post` as `stocks`. Off, the widget
    shows no card and asks for no price.
- **Repository cards.** `sources/github/RepositoryCard.svelte` (in the frame it shares with the
  account card, `ActivityCard.svelte`) shows a repository someone
  starred, created or forked: a shadcn `Item` like a stock card's, with no fill of its own when
  hovered. It has its owner's picture (32 px, round for a person and square for an organization,
  as on GitHub; the first character without one), its `owner/name` (which breaks after the slash
  where it must), its description (two lines), its language and its stars (a `Metric`). The
  picture is a button that opens it alone in the media viewer, as the avatar of the person does
  ("View rust-lang's avatar", `cursor-zoom-in`), so the card is not an `<a>`: its name is the link
  to the repository, and a click elsewhere on the card opens it too (`postLink`). A fork's card is
  of the fork; over the row, "Forked from engines/loom" links to the original, with its owner's
  picture and a `git-fork` icon: a `PostContext` line of the `fork` kind (`forkedFrom` in
  `activity.ts` makes it), as a reply has. The language has a dot in the colour GitHub gives it, set
  inline: the one colour in the app that is no role. It is always beside the language's name, in
  a hairline that keeps it apart from a surface of its own colour, and only a hex colour is
  taken (`activity.ts`).
  - **Account cards.** `AccountCard.svelte` shows a person or an organization someone followed in
    the same card: the picture, the name and `@handle` (the handle alone without a name), the
    bio (two lines), the repositories and, of a person, the followers (each a `Metric`). It
    opens the account's page, and resting on it previews nothing: it is the profile.
  - **Grouped stars.** One person's stars next to each other in a feed, each at most a day after
    the one below it (`TOGETHER_MS`), show under one header: "Starred 2 repositories" and the
    age of the newest. The rows after the first are the card alone, in the text's column, 8 px
    under the one before, with no rule between them; a screen reader hears whose each is. One
    person's follows do likewise, users and organizations apart ("Followed 3 users"). See
    `groups` under [Recipe: add a data source](#recipe-add-a-data-source).
- **Post and profile links.** `postLink(url)` (`sources/kit/link.ts`) is an attachment: it
  marks the element `data-post-link` and opens the URL with `window.open(url, '_blank',
  'noopener,noreferrer')` on a primary or middle click, unless `opensPost` says no: the click
  was handled already, landed on (or in) a link, button, form control, video, `role="button"`,
  `"link"`, `"slider"` or `"group"` (galleries and their players) within the post, landed in a
  linked post nested in it (a quoted post opens its own link), or ended a text selection in the
  post. It is mouse-only, so a post with a link also links its `Timestamp` (`href`, a tab stop
  named "Open post, 5 minutes ago"). Linked posts show `cursor-pointer`; a linked quoted post also
  `hover:bg-accent/40`, unless the pointer is on a linked post inside it, which shows it instead.
  `ProfileLink.svelte` wraps an author's name and handle in one `<a>` (new tab) to their
  profile, and a plain `<span>` without one; the name and the handle each underline
  only while pointed at. The timestamp link is not underlined.
- **Profile previews.** Resting the pointer on a person's name in a feed's post opens a card
  (`sources/kit/ProfilePreview.svelte`, a shadcn `HoverCard`) with their profile: banner,
  avatar, name, badges, handle, bio, location, the month they joined, Following and Followers.
  It has no setting; which feeds have it is the source's say (`profiles` in its definition).
  - **Which names.** An `@mention` in a text (`ShownSpan.mention`, set by `feedText` on a
    span that is a handle alone and links to its page, so posts stored before have it too), an author's name and
    handle (`ProfileLink` with a `person`), the person named in a "Replying to" or "Reposted
    by" line and those tagged in media; in a quoted post and a translation alike. Not an avatar
    (a click opens the picture), a List widget or the card itself. A badge (`[data-badges]`) is
    not its person's name: one that stands for an account (`FeedBadge.handle`: the organization
    an X account belongs to) previews that account (`badgeUser`), and the others have their
    tooltips.
  - **When.** `kit/hover-preview.svelte.ts` has the rules, for this card and the parent post's
    (`HoverPreviewState`, one a page: `hoverPreview`, so one card of either kind shows at a
    time), and `kit/HoverPreviewCard.svelte` is the card both are drawn in. A name has only an
    attachment with a few listeners,
    `{@attach preview(() => person)}` (`useProfilePreview` in `kit/profile-preview.svelte.ts`,
    which reads the resolver
    `FeedWidget` provides with `provideProfiles`; about 4 µs a name). It opens after 500 ms
    (`OPEN_DELAY_MS`) on a `pointermove`, never on `pointerenter`: rows slide in under a still
    pointer all the time, and must open nothing and ask upstream nothing. So Bits UI's own
    trigger is not used (it opens on entering, and names a link a button); the content is
    given the name as its `customAnchor`. Keyboard focus (`:focus-visible`) opens it too, a
    touch never does, nor does a drag. It closes 300 ms after the pointer has left both the
    name and the card (`CLOSE_DELAY_MS`: the time to cross to it), on Escape, on a press on
    the name, which opens the profile as ever, and when the name leaves the widget's view (an
    `IntersectionObserver`) or the page; dismissed, it stays closed until the name is come to
    again. The person is read when the name is pointed at, so a post whose counts are updated
    keeps its card.
  - **The profile.** `kit/answers.svelte.ts` (`Answers`, one for each kind of card: `profiles`)
    asks `GET /profiles/<resolver>/<handle>` (`api.profile`) as the card opens, keeps up to 200
    answers and asks again for one older than 5 minutes (`FRESH_MS`), showing the old one
    meanwhile. `feedProfile` (`kit/profile.ts`) reads the answer. Until it comes, the card
    shows what the post knows of them (the name, badges and avatar; only the handle of a
    mention) and still `Skeleton`s in the places of the rest. A lookup that fails leaves that
    and one `type-report` line: "Profile unavailable." (404), "Encountered a rate-limit.
    Expected to reset at …" (503) or "The profile could not be loaded." The next opening asks
    again, but not within 15 s of a failure, before a rate limit's end (15 minutes at most) or
    within 5 minutes of a 404.
  - **The card.** `+page.svelte` mounts it only while it shows, loaded on demand and preloaded
    when idle. It is 20rem wide, its banner a 3:1 band (`bg-muted` without one, so the height
    does not change for it) with the 56 px avatar over its lower edge, the bio at most six
    lines. A click on the banner or on the avatar picture (`ViewableAvatar`) opens it alone in the
    media viewer, which closes the card (`HoverPreviewCard` closes either kind as it opens).
    The number of each count links to the page listing those accounts (new tab), where the profile
    gives one (`following_url`, `followers_url`; X's are `x.com/<handle>/following` and
    `/followers`). It is a `tooltip` to a screen reader (`role`, and the name's `aria-describedby`
    while it is open): it never takes the focus, and holds nothing the profile's own page,
    which the name links to, does not. Its links, its pictures and the bio's links work with the
    pointer.
- **Parent post previews.** Resting the pointer on the "Replying to" line above a post opens a
  card (`sources/kit/PostPreview.svelte`) with the post replied to: the author's avatar, name,
  badges and handle, the post's age, its text, gallery and poll results, and nothing else (no
  counts, quoted post, link preview or stock card). It has no setting; which feeds have it is
  the source's say (`posts` in its definition), and a line without a link has none.
  - **When.** By the profile preview's rules (`hoverPreview`). The target is the whole line, all
    that its hover fills (avatars and button too), but for the name in it, which previews the
    person: an event is the innermost target's that has something to preview. The line carries
    `{@attach previewPost(() => context)}` (`usePostPreview`, `kit/post-preview.svelte.ts`,
    which reads the resolver `FeedWidget` provides with `providePosts`), and so does its "Open
    parent post" button for the keyboard's focus alone (`keyboard`), since focus on the name
    opens the profile. The card opens beside the line either way (`anchor`).
  - **The post.** `parentPosts` (`kit/answers.svelte.ts`) asks `GET /posts/<resolver>?url=`
    (`api.post`, `postPath`) and keeps answers as it does profiles; `feedPost`
    (`kit/parent-post.ts`) reads one, its text cut at `MAX_QUOTE_TEXT`. Until it comes, the card
    shows the person the line names and still `Skeleton`s. A lookup that fails leaves that and
    one `type-report` line: "Post unavailable." (404), "The post could not be loaded." or the
    rate limit's. A post with nothing the card shows (a link's card alone) says "No text, media
    or poll."
  - **The card.** 24rem wide, no taller than the room it has: it opens above the line where
    there are less than 400 px below and more above, and a taller post scrolls inside it. The
    gallery and poll are the feed's own (originals, explicit items hidden until clicked), and
    a text that came with a translation shows it while the dashboard's "Translate Posts" is on (only
    then does the card ask with `translate=true`), with the button that switches it (`TranslateButton`) at the end of its author line, as in a feed;
    what was switched is forgotten when the card closes. A click on the card opens
    the post (`postLink`), and one on the avatar picture (`ViewableAvatar`) the picture alone in
    the media viewer; opening the viewer from it closes the card.
- **Badges.** `sources/kit/UserBadges.svelte` shows an author's badges between their
  name and handle, in posts (16 px) and quoted posts (14 px). They stand in no link of the
  author's: the name and the handle are a link each, to the same profile, and only the name's is
  a tab stop. An icon takes its tone's colour: `check` and `shield` are filled with
  the check knocked out in the background colour, `star` and `crown` filled, the rest outlines.
  A picture keeps its colours, is cropped to a square (`object-cover`) inside a `border-border`
  hairline, which keeps a logo the colour of the surface apart from it, and falls back to the
  icon or the label if it fails to load. On X posts it is the organization the author
  belongs to, after the check; resting on it previews the organization's profile (see "Profile
  previews"), and it is a link to the organization's account (`FeedBadge.url`, new tab) and a tab
  stop, so a click opens that and a right click has the browser's menu for it. A badge without an
  account is no link: a click on it opens the post. A
  badge with neither is a tag (`text-[0.625rem]`, a tinted border and background, at most 6rem
  wide). Each has a tooltip with its label, but for one with a profile preview, which names it. A
  post stored before its badge had a handle keeps the tooltip. In a container (`@container`, the post or the quoted
  card) narrower than 18rem only the first badge shows, and the name keeps a minimum width, so
  badges never squeeze it out. Context lines don't show badges.
- **Avatars.** `sources/kit/ViewableAvatar.svelte` shows a post's (or quoted post's) author
  avatar, and the avatars of a reply or repost line. With a picture, it is a button ("View Ada
  Byte's avatar", `cursor-zoom-in`) that opens the picture alone in the media viewer; with
  only initials, or once the picture fails to load (`Avatar`'s bindable `failed`), it is plain
  and a click falls through to the post.
- **Emoji.** Text shows emoji as Twemoji pictures from the
  [jdecked fork](https://github.com/jdecked/twemoji) (`@twemoji/api`), so they look the same on
  every system. Render user or upstream text with `<EmojiText text={...} />`
  (`emoji/EmojiText.svelte`), never as `{text}`: post text (`RichSpans`, except inline code; code
  blocks stay plain), author names, reply and repost lines, notes, link previews, badge tags,
  the viewer's alt text, every `SimpleTooltip`, widget titles and the dashboard name (sidebar,
  its rail tooltip, the phone header). A lone emoji sized like an icon (a widget's emoji icon)
  uses `emoji/Emoji.svelte` instead; both share the set of pictures that failed to load
  (`emoji/failed.ts`). `emojiParts` (`emoji/emoji.ts`) cuts a text into plain
  runs and emoji with `@twemoji/api`'s regular expression (ASCII text skips it; results are
  cached, 500 texts) and names each SVG the way the fork does (code points, U+FE0F dropped
  outside ZWJ sequences). Each emoji is an inline `<img>` 1.2em square whose `alt` is the emoji,
  so copying, screen readers and accessible names keep the text. The SVGs load from jsDelivr
  (`EMOJI_BASE`, the fork's `assets/svg/` pinned to the package's version); one that fails to
  load shows as the emoji character everywhere. Inputs (renaming, forms), `aria-label`s and the
  page title keep native emoji. Initials (`Avatar`, the demo's avatars) use each word's first
  letter or digit, never an emoji.
  - **Names.** Pointing at an emoji in a text for 400 ms shows its name in a tooltip
    (`emoji/EmojiTooltip.svelte`: "party popper", "thumbs up: medium skin tone"). One tooltip
    serves the page, mounted in `+layout.svelte`: it listens on the document for the
    `data-emoji` that `EmojiText` puts on each emoji, so rows cost nothing more for it. Going on
    to another emoji shows that one's at once. It closes when the emoji is left, on a press, a
    scroll and Escape, and a touch opens none. An emoji inside what has a tooltip of its own (a
    badge, a renamable title) shows that one alone; a lone `Emoji` icon and emoji in code have
    none. The names (`emojiName`, `emoji/names.ts`) are Unicode's English ones (CLDR, by way of
    emojibase) in `emoji/names.json`, 22 KB as sent, loaded when the first emoji is pointed at.
    `node scripts/emoji-names.js && pnpm fmt` writes that file: run it when `@twemoji/api` is
    updated.
- **Animated images.** GIF, APNG, animated WebP and AVIF play in galleries and the viewer.
  `animationBadge` (`kit/gallery.ts`) decides which images are animated: the payload's
  `animated`, else a `gif`/`apng` extension or `data:` type. Browsers cannot pause an `<img>`,
  so `kit/AnimatedImage.svelte` covers a paused one with a still frame drawn on a canvas
  (`drawStill` in `kit/animation.svelte.ts`; drawing works across origins, it only taints the
  canvas). A canvas only ever gets an `<img>`'s first frame, so once an image passed as
  `animated` (galleries and the viewer) has played, an `AnimationPlayer`
  (`kit/animation.svelte.ts`) fetches it, decodes it and plays its frames on a canvas over the
  `<img>` (each for its own duration, over 10 ms or else 100 ms, as browsers show them; looping
  as the file says, then `ended`): a pause keeps the frame shown and playing goes on from it.
  Where it cannot, the `<img>` plays and a pause shows the first frame. A gallery tile shows a badge ("GIF", "APNG", "WEBP", "AVIF") that plays and pauses
  it; the "+N" tile stays still. Gallery animations play on their own only when the dashboard
  setting "Autoplay Animated Images" (`dashboards.autoplay_animations`, off by default, read
  through `hasDashboard()`/`getDashboard()`) is on and the system does not ask for reduced
  motion; otherwise they show a still frame until played. They also pause while the viewer is
  open. The viewer plays the animation it opens (unless reduced motion) and has a video's
  controls for it (see "Media viewer"); thumbnails stay still.
  `AnimationPlayback` holds the choices, per gallery and per viewer. Like the other dashboard
  settings, the switch applies at once and is reverted if the save fails.
  - **The player.** `frameIndex`, `frameCount`, `paused`, `ended` and `rate` are for controls to
    read; `seek`, `stepFrame`, `setRate`, `hold` and `release` (a seek bar being dragged:
    playback waits, though it still counts as playing) move it. `loop` says whether it plays over
    and over: at first whether its file does (one that repeats a set number of times does not, and
    keeps that number), until `setLoop` has it play for ever or stop at its end. One frame is decoded at a time,
    and of the frames asked for meanwhile only the newest is next, so the picture follows a drag
    as fast as it can be decoded. Whoever controls an animation (the viewer, the mini player)
    passes `AnimatedImage` an `onplayer`: the player is then opened once the image has loaded,
    played or not, and handed over before it shows a frame (`null` when it cannot have one).
  - **Decoding.** `openFrames` (`kit/frame-decoder.ts`) gives any frame of a file, whole, with
    WebCodecs' `ImageDecoder`. Where the browser has none (Safari; any browser on plain HTTP at
    a LAN address, which is no secure context) a library does, for whoever passes `onplayer`
    alone: a feed's galleries never decode on the main thread. `kit/frame-libraries.ts` has
    them, each a download of its own made when an image first needs it: gifuct-js (GIF) and
    apng-js (APNG), whose patches `LayeredFrames` puts together (keeping up to 64 MB of what it
    made to go back from), and wasm-webp (WebP: 482 KB of WebAssembly, 153 KB as sent), which
    decodes every frame at once, so a file over 256 MB decoded (`MAX_WEBP_BYTES`) is left
    alone. Their frames, times and repetitions were the same as `ImageDecoder`'s for every
    disposal and blend mode when compared on 2026-12-25. What is left with play and pause: an
    animated AVIF without `ImageDecoder` (no library was found for it), a host without CORS and
    a file with a single frame. The build warns that wasm-webp's "module" was externalized: its
    code for Node, which never runs.
- **Inline videos.** A video tile is a player (`kit/GalleryVideo.svelte`). Before it has
  started, it shows a play button and the length, and a click (or Enter/Space) plays it. Once
  it has started, a click on the tile opens the media viewer at the video instead, and pointing
  at it, focusing into it or tapping it shows its controls, two pieces afloat over its foot
  with the video showing between them: a play/pause button at the left (the only way to pause
  it inline) and the time at the right (a badge like the length's; hidden in a tile narrower
  than 8rem, a container query, and when there is no time to tell). Only the button takes the
  pointer, so a click between the two, or on the time, opens the viewer like any other on the
  tile. Focus that leaves the tile for nowhere is looked at again a task later before the
  controls go: a control first focused is rendered anew by its tooltip, which focuses it
  again. Seeking and sound are left to the viewer, whose controls are
  `kit/VideoControls.svelte`. While it plays, a thin progress line shows along its foot, under
  the controls too.
  Opening the viewer hands the position over to it. One video plays at a time: starting
  one pauses the other, the mini player's too, and opening the viewer pauses every video but
  the mini player's (`pauseAll`). A looping clip (`FeedVideo.loop`: a GIF, which X delivers as
  a video) takes no part in that: it pauses no other video and none pauses it, though the
  viewer's opening pauses it. A playing tile pauses once scrolled out of view, and a video loads
  only its metadata (nothing, with a poster) until played. One left paused (or at its end) for
  five minutes (`PAUSED_STOP_MS`) stops: the tile takes a new player and a new `<video>`, so it
  is as it was before it first played (poster, play button, length) and starts over when played.
  Videos start muted; mute and volume are shared by every video and kept in `localStorage` (`playback` in `kit/video.svelte.ts`,
  where `VideoPlayer` holds one `<video>`'s state, attached with `{@attach player.attach}`).
  A video without a sound track shows no mute button in the viewer (no volume
  flyout either, and M does nothing): `detectAudio` reads `audioTracks` (Safari) or
  `mozHasAudio` (Firefox), and in Chromium, which only counts decoded sound, takes none
  decoded by `canplay` as none at all (rechecked as it plays). Until it knows, the controls
  show. The answer is remembered by URL (500 videos), so the viewer and a row scrolled back
  know at once. A stream (`FeedVideo.stream`: a broadcast) loads nothing until played, poster
  or not, since its address is asked of its source then, and is taken to have sound. Before
  it plays, the tile's badge says "Live" in place of the length while it is `live`, and a
  second badge beside it how many watched or watch (`viewsLabel` in `kit/gallery.ts`; it
  gives way in a tile narrower than 11rem). `VideoPlayer.live` says a video is being broadcast: the payload's word until
  the video tells (an endless `duration`, or a length, which ends it); it has no length,
  nowhere to seek and no frames to step, and the tile's controls and `VideoControls` say
  "Live" in place of the times. Where the browser plays no HLS by itself (`canPlayStreams`: Firefox), and
  once a stream has failed to play, a click on the tile opens the post it belongs to
  (`postUrl`) in a new tab instead. A video of sound alone (`audio`: a Space, the demo's audio
  rooms) shows no picture: its tile is a row with a play button, "Live" or the time, and the
  count. It never plays in its row and never opens the viewer: a click starts it in the mini
  player (see "Mini player"), in place of what that held, so it plays on when its row scrolls
  away, and `GalleryVideo` makes no `<video>` for it. While the mini player holds it
  (`miniPlayer.holds`), the row shows the mini player's state (play or pause, the time) and a
  click plays and pauses it there. It is never muted (the shared mute is for videos one can
  watch without sound), though it plays at the shared volume.
- **Media viewer.** `kit/MediaViewer.svelte` is a full-screen lightbox. The item is as large
  as the screen allows, up or down, less 72 px gutters at the sides for the previous/next
  buttons (none below 640 px, where the buttons float over it). On a picture, a click zooms in
  at the pointer (`kit/ZoomableImage.svelte`; to the picture's own pixels, 2x to 8x the
  fitted size), the wheel (or a trackpad pinch) zooms in and out at the pointer between the
  fitted size and 8x, dragging pans (clamped so no gap shows), and another click zooms back
  out. Zooming eases over 200 ms; moves change only `transform` (geometry in `kit/zoom.ts`).
  A video (`kit/ViewerVideo.svelte`) plays as soon as it is shown, from where its inline
  player was (or the mini player's, paused if that was: `mediaViewer.takeStart`); a click
  plays and pauses it. The wheel, a trackpad pinch or a two-finger touch
  pinch zoom it at the pointer (fitted size to 8x, eased like pictures), and dragging pans it
  while zoomed (kept on screen). Its
  controls (play/pause, skip back and on, time, seek, volume, loop, playback speed, full screen) top the floating
  panel, which floats over the video, as over a picture; in a panel narrower than 36rem (a
  container query) the time and the seek slider take a line of their own over the rest. The skip
  buttons ("Skip back 15 seconds", "Skip forward 15 seconds") move `SKIP_BUTTON_SECONDS` a press,
  presses adding up, stop at the video's ends and wait for its length; a live broadcast has none.
  The speaker button mutes and
  unmutes; pointing at it (or keyboard focus on it) shows a flyout above it with the volume
  and a vertical slider (`kit/VolumeMenu.svelte`, part of the panel, so Tab reaches the
  slider). The wheel over either changes the volume by 5 points a notch (`volumeWheel` in
  `kit/volume.ts`; a trackpad's small movements add up), up from 0 when muted. The speed menu (`kit/SpeedMenu.svelte`, 0.25x to 2x, rendered inside the viewer so
  it also shows in full screen) sets `mediaViewer.rate`, which carries from one video or
  animated image to the next and resets to 1x when the viewer opens. The loop button
  (`kit/LoopButton.svelte`, before the speed menu; a toggle named "Loop", its icon crossed out
  while off) says whether the item starts over when it ends. Untouched, each does as it does by
  itself (a looping clip loops, another video ends, an animated image goes by its file); what a
  press makes of it is that item's alone, by URL in `mediaViewer.loops`, until the viewer closes.
  It changes nothing of whose turn it is to play (`VideoPlayerOptions.loop`), and a live
  broadcast, which has no end, has none. Keys: Space or K play/pause, J/L skip 5 s,
  `,`/`.` pause and step one frame back and on (`VideoPlayer.stepFrame`: the frame's length is
  measured from the frames presented, `requestVideoFrameCallback`, else 30 fps is assumed; a
  held key's repeats wait for the frame being sought, so it steps through every frame no faster
  than the browser decodes them, and seeks asked for during another replace each other rather
  than queue),
  `<`/`>` slow down and speed up, M mutes, F toggles full screen; arrow keys on the seek slider
  skip 5 s too. While it plays, everything but Close (and the pointer) fades out after
  2.5 s without pointer or key activity, unless the pointer is on the panel, a control has
  keyboard focus or the speed menu is open. At the top right, Download saves the original
  file (`kit/download.ts`: fetched, so it keeps its bytes, type and name, from
  `Content-Disposition`, the URL or
  `image-N.<ext>`/`video-N.<ext>`; a file of another origin without CORS opens in a new tab
  instead), Save frame (videos and animated images) saves the frame shown as a PNG at the
  item's own size (a video's through `saveFrame`, drawn on a canvas, named
  `<video>-01m23.456s.png`; an animated image's through `ZoomableImage`'s and
  `AnimatedImage`'s `capture`: its `AnimationPlayer` decodes the frame shown again
  (`AnimationPlayer.capture`), named `<image>-frame-12.png`; without a player, the first frame, `imageFrame`, read again with CORS when needed), Copy link copies the link
  to the post the gallery belongs to (`copyText`; a check mark for 2 s, announced; shown only
  when the post has a link: `Gallery`'s `postUrl`, passed to `mediaViewer.show`, the item's own
  `url` or a quoted post's; an avatar opens without one) and Close closes. The viewer's video
  plays without CORS, so any host plays it, but then the page may not read its pixels; for
  such a video `copyFrame` loads a hidden copy with `crossOrigin="anonymous"`, seeks it to the
  same time and draws that (`video.twimg.com` answers CORS for any origin). Only a host without
  CORS fails, with a toast. Pop out (`picture-in-picture-2`, after Save frame; or P) hands a
  video or an animated image that shows (not one blurred, nor one that failed) to the mini
  player, which goes on from the same position, at the same speed, playing or paused as it
  was, looping or not if it was told to, and closes the viewer (see "Mini player"). An animated image has a row of controls too
  (`kit/AnimationControls.svelte`, the panel then as wide as a video's): play/pause (Replay once
  it has ended), previous and next frame (each pauses it, round the ends), a seek slider with a
  position a frame, the frame shown of how many ("12 / 40": no times, and the number Save frame
  names the file by), the loop button, the speed menu and the format's badge. Dragging the slider shows each
  frame it passes, playback held until it is let go. Its keys are Space or K, `,`/`.` (a held
  key's repeats wait for the frame being decoded, so none is skipped), `<`/`>` and P, and the
  arrow keys on the slider step a frame. While its player is being opened only play/pause works
  and the count is "– / –"; one that has none gets play/pause and the badge, centred. In a panel
  narrower than 28rem (a container query) the slider takes a line of its own over the rest, and
  under 20rem the badge gives way. A floating panel at the bottom centre holds these controls,
  the description (alt text) and the thumbnails (videos marked with a play glyph). While a
  picture or video is zoomed in, the panel, previous/next, Download, Save frame and Copy link fade out (only Close stays; the
  viewer keeps the focus a hidden control had), and they return once it is zoomed all the way
  out. The panel also makes way while the mouse is off the item (`kit/viewer-hover.ts`), so a
  picture shows whole without zooming: it shows only while the mouse is on the picture or
  video (`data-media`) or on the panel itself (`data-panel`, shown or not, so a panel below a
  wide picture can be reached; its open speed menu holds it too). On the space beside the
  item, on previous/next or the buttons at the top, or out of the window, it fades out after
  250 ms (`AWAY_MS`, the time to cross from a wide picture to its panel) and is back at once.
  It follows `pointerover`, not every move. Hidden so, it is only transparent: it keeps its
  place and its controls, and it shows while one of them has the focus a key press moved
  there (Tab, or the key that closed its menu; not `:focus-visible`, which a clicked
  thumbnail gets too once an arrow key changes the item; a control removed with the focus
  sends no event, so that focus is looked at every `AWAY_MS` while it alone holds the
  panel). Nothing hides before the mouse
  first moves (a viewer driven by the keyboard keeps its panel), for a touch or a pen (a
  touch brings it back), or for an item that failed to load, which has nothing to point at.
  Arrow keys, Home/End and swipes (unzoomed) change the item, stopping at the first and
  last (previous/next are disabled there); Escape or a click beside the item closes it. Its
  state is the `mediaViewer` singleton (`kit/viewer.svelte.ts`); `+page.svelte` mounts the
  viewer while it is open, so it survives the feed row unmounting, and preloads it when idle.
  A stream has no Download and no Save frame (there is no file of it, and its host lets no
  page read it), and no thumbnail without a poster.
- **Mini player.** `kit/MiniPlayer.svelte` is a small player that floats over the dashboard
  (the grid and the phone's deck alike) and goes on playing one item whatever its post does:
  scrolled out of view, unmounted far down a feed, trimmed from it. It plays a video, a
  broadcast, an animated image, or a video of sound alone (a Space), which is a bar 48 px high
  with no picture. Its state is the `miniPlayer` singleton (`kit/mini-player.svelte.ts`): the
  gallery and the index of its item, the post's link, the gallery's `RevealedMedia` and, for a
  video, its `VideoPlayer` (made by `show`, so a Space's row and the viewer read it without
  the component). `+page.svelte` mounts the component while it is open, loaded on demand and
  preloaded when idle, like the viewer. It holds one item at a time, plays until it is closed
  and is gone after a reload.
  - **Getting there.** The viewer's Pop out (or P; see "Media viewer") hands over the item it
    shows: `miniPlayer.show(media, index, { time, frame, paused, rate, loop, postUrl, revealed, focus })`
    (`loop` only if the viewer's loop button was used, `time` is a video's position, `frame` an animated image's, whose player the mini player
    takes from its picture: `adopt`).
    Each hand-over makes a new `<video>`, so a broadcast buffers again for a second or two; a
    live one starts at its live edge (`VideoPlayer.resumeTime` is 0 for it). A Space's row
    starts it there itself (see "Inline videos"). "Open in viewer" (not on a bar, which has a
    link to its post in its place) opens the whole gallery again at the item, and the viewer
    takes it back where it is: `mediaViewer.show` asks `miniPlayer.holds(item, postUrl)` (the
    same file, as sound alone or not, of the same post: the demo's clips are in many posts)
    and `take()`s its position, its speed, its loop and whether it was paused, which closes the mini
    player. Opening the viewer from the item's own tile does the same.
  - **Playing.** Its video is `floating` (`VideoPlayerOptions`): the viewer's `pauseAll` leaves
    it, so a Space plays on under the viewer. A video started anywhere else still pauses it,
    and starting it pauses that one (a looping clip apart, see "Inline videos"). A click on
    the picture plays and pauses it. Its controls show while the pointer is on it, the
    keyboard is in it, for 3 s after a tap and while it is paused: at its foot play/pause,
    the time or "Live" (in one 18rem wide or more), a seek slider (files only) and mute (when
    it has sound); at its top right "Open in viewer" and Close. They are pieces afloat like a
    video tile's, fading over 120 ms, and while they are out of sight a progress line shows
    along its foot. A bar shows its controls always: a grip (where to hold it), play/pause,
    the time, the seek slider (from 18rem), "Open post" and Close. An animated image has
    play/pause and its badge ("GIF"), and goes on from the frame it was on in the viewer, at
    the same speed, or is still as it was there. An item
    that fails says so in a `type-report` line, with Close. An explicit item that is blurred
    again (it was hidden again in its gallery, or the dashboard's blur was turned on meanwhile)
    pauses under "Explicit" until it is clicked.
  - **Moving.** A press that moves more than 5 px drags it anywhere in the window (pointer
    events with capture, so touch works; Escape calls the drag off), and four corner handles
    outside its frame resize it, its shape kept: the item's own aspect, between 1:2 and 3:1,
    the payload's until the media has loaded; a bar only gets wider, 240 to 560 px. A picture
    is 200 px wide at least and 80% of the window's width and height at most. A move writes
    `transform` alone, and only when it changed. Where it is left is a `MiniBox`
    (`kit/mini-geometry.ts`, pure and unit-tested: `place`, `anchor`, `move`, `resize`,
    `grow`): the window's nearest corner, how far it is from that corner's edges and how long
    its longer side is. So it stays by its corner when the window is resized, comes back
    inside a smaller window, and a tall video is no larger than a wide one. The box is kept in
    `localStorage` (`overlord:mini-player`); at first it is at the bottom right, 16 px in, its
    longer side 360 px.
  - **Keyboard.** It is a `region` named "Mini player" with a tab stop of its own (its
    controls are out of sight while a picture plays), and it takes the focus when the viewer
    hands it an item (the viewer's `onCloseAutoFocus` then leaves the tile it was opened from
    alone). With the focus in it: Space or K play and pause, J and L skip 5 s, M mutes, Escape
    closes it; Alt and an arrow key move it 16 px, and with Shift resize it, the corner it is
    kept by staying (right and up larger, left and down smaller).
  - **Look.** `bg-popover` on a `border-border` hairline, `rounded-lg`, no shadow and no
    `backdrop-filter`. It is `z-40`: over the sidebar and the widgets, under menus, dialogs,
    the viewer and toasts (`z-50`); `brand/design-system.md` ("Layers") has the value.
- **Demo media.** About one demo post (and quoted post) in five with a gallery has one to four
  other demo authors tagged in it (`tagged` in `demo.rs`). About one demo post (and quoted post) in six with a gallery says "Made with
  AI", and one in twelve of all "Paid partnership" or "Parody" (`disclosures` in `demo.rs`).
  About one demo post in eight carries a note (context, a content warning or a dispute), about one in four replies to one to four other demo authors (each such reply links to a made-up post from 5 minutes to 3 days older, told by the `demo` post resolver, `DemoPosts` in `demo.rs`: the same post for the same link, one in five a poll, a third of the rest with a gallery, one in eight unavailable) and about one in six
  was reposted by one to three of them, about one in six goes on the post before it as a
  thread (`goes_on` in `demo.rs`: by the same author, a reply to that very post, never after
  a repost; about one post in eight starts a thread and a thread goes on about every other
  time, so threads of two to five posts turn up; the feed's state keeps the last post,
  `DemoState.last`), and about one in six quotes an earlier post (5 minutes to
  3 days old) by another of them: text, text and a gallery, or only a gallery (no links in the
  text); about one such quote in eight is unavailable, for a random reason, and about one of the
  others in four quotes an earlier post by a third author in turn (made the same way, an
  unavailable one now and then). About one in four posts without a gallery links to one of a few made-up articles
  (`*.example.com`, `.org` and `.net`), shown as a link preview: most with a generated
  1200x630 cover picture, some without a description or a site name (showing the host). About
  one in eight of the rest asks a question (its text) with a poll (`POLLS` in `demo.rs`): two to
  six options with a label, an emoji or both; most with votes and a total, some without a total,
  a few without votes; closed, open or without an end time. Two of the polls picture their
  options with generated 600x600 SVGs: one every option, one every option but its last ("None
  of these"). Open polls gain votes with the engagement updates: every
  second, one to three of the 20 newest posts, mostly the top few, gain likes, reposts and
  replies (`engage` in `demo.rs`), so rolling counts are always there to see. About one demo
  post in eight has a like animation (`LIKE_ANIMATION`: `web/static/demo/like.json`, a star that
  turns into a heart, drawn for the demo). Every demo post, quoted post and author links to a made-up `example.com` page
  (`https://example.com/@handle` and `.../posts/<id>`), and every demo author has an avatar
  picture: their initials on a gradient of their hue (a 256 px SVG data URL). Most demo authors
  carry badges (`badges` in `demo.rs`): a verified check (blue, or amber for an organization), a
  staff shield, a "Bot" or "Mod" tag, a subscriber star, a protected-account lock and an
  organization's logo (an SVG data URL; `LAB`, which has a profile and posts nothing); some carry none. One author's name ends with an emoji.
  Each has a made-up profile, told by the `demo` profile resolver (`DemoProfiles`, `TOLD` in
  `demo.rs`: one without a banner, one without a bio and a location), and about one text in six
  mentions one or two other demo authors by a link to their profile. About one text in eight
  ends with a hashtag, two of the three with a generated picture (`FLAGGED` in `demo.rs`), as
  have one bio and the demo's `#RustLang` trend.
About one post (and quoted post) in three has one or two runs of emoji between its words and
about one in four ends with some (`EMOJI` in `demo.rs`: skin tones, ZWJ sequences, a flag). About
one post (and quoted post) in three formats one to three runs of words with one to three marks
each (bold, italic, underline, strikethrough, inline code, an `example.com` link), and about one
in eight is structured: a heading now and then, a paragraph, then a bulleted or numbered list
(sometimes with a nested list), a code block, or both, and now and then a block quote. The demo source gives about a third of its posts a gallery: generated SVG
  pictures, animated images, short clips, or a mix, about one item in ten of them explicit
  (each for itself, so galleries with one blurred tile among others turn up); about one such post in four is media-only
  (no `body`), shown as the author line and the gallery. The clips, their posters and the
  animations are files in `web/static/demo/` (generated with ffmpeg's `gradients` and `life`
  sources: H.264/AAC MP4 and WebP; `life.gif`, the APNG `spiral.png` and the animated WebP
  `drift.webp`),
  served with the web app. The server does not compress `video/` or `audio/` responses, since a
  compressed response loses `Accept-Ranges`, which Safari needs to play a video. About one
  demo post in five that shows nothing else below its text (and quotes nothing) carries a
  broadcast or, one in three, an audio room (`broadcast` in `demo.rs`), by its author or
  another: a quote of that kind with a title and one of the clips as its video, with a count
  of views, or live (no length, a count of those watching); an audio room plays a clip's
  sound alone. About one broadcast in six has not started: its cover and "Scheduled for …".
  The clips are files, not streams, so they play in every browser. About one demo post (and
  quoted post) with text in ten is one of a few written in another language (`FOREIGN` in
  `demo.rs`: Japanese, German, Spanish, French, Brazilian Portuguese, Korean, Arabic, Chinese
  and one whose language is not named), with its translation; never a poll's question. About
  one demo post in five that shows nothing below its text (no broadcast either) names one of
  six made-up assets by its cashtag (`ASSETS` in `demo.rs`: five stocks and a coin worth a
  few cents) and carries its stock card, with a generated logo. The `demo` stock resolver
  (`DemoStocks`) tells what it trades at: a walk seeded by the day and the asset, a price
  every 5 minutes since midnight UTC, so every card of an asset shows the same and its chart
  grows through the day.
- **Other tabs.** A change saved in one tab shows in every other tab of the same dashboard
  (and on other devices) at once: `+page.svelte` calls `DashboardStore.sync(id)`, which
  subscribes to the dashboard and calls `refresh()` on `dashboard_subscribed` (so a reconnect
  misses nothing) and on each `dashboard_changed` from another client. `refresh` reloads the
  dashboard and its widgets and takes them, except for layouts this tab has not saved yet.
  It never undoes a change of its own: every request
  that changes the dashboard goes through `#write`, a reload waits until none is in flight,
  and one that a write overlapped is done again. One reload runs at a time, plus one for
  changes announced meanwhile. Unchanged widgets keep their objects, so nothing showing them
  updates. `Grid` moves gridstack's items to positions that change in `widgets` (`place`:
  `grid.load(layouts, false)`, all at once so they do not push each other), except while a
  widget is dragged or resized. Layout moves are saved 500 ms after they end (the debounce),
  so other tabs see them then.
- **Errors.** Removing a widget is optimistic; on failure only that widget is put back. Layout
  saves run one at a time. A failed save shows a toast and is retried with the next layout
  change, using each widget's current position; a save the server rejects (4xx) is not
  retried. Layouts the server would reject (`isValidLayout`) are never queued.

## Definition of done

- All checks in [Commands](#commands) pass.
- After a change in `server/`, the server image is rebuilt from the final code, whether or not
  the Docker dev stack was running, and the change is confirmed in the running app (see
  [Docker dev session](#docker-dev-session-with-hot-reload)).
- Generated bindings are committed and in sync, so `cargo test` leaves no diff.
- New behaviour has tests: Rust integration tests for API and DB, vitest for pure TS logic.
- Media a change adds or touches is the original or the best its upstream has, wherever it
  shows (see "Media is the original" under [Recipe: add a data source](#recipe-add-a-data-source)).
- The UI works at desktop and phone widths, in light and dark themes (and the Obsidian theme),
  with the keyboard, and
  shows loading, empty and error states.
- New environment variables are documented in `.env.example` and here, and in README.md if
  someone running Overlord sets them.
- This file is updated whenever you change the architecture or add an extension point.

## Design Direction

The approved brand identity and design system are documented in: /Overlord/brand

These documents are authoritative. All new UI must follow
the established visual language. Do not independently
introduce new design directions or styling conventions.
