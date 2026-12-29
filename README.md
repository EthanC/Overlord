<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/identity/logo/lockup-horizontal.svg">
    <img src="brand/identity/logo/lockup-horizontal-light.svg" alt="Overlord" height="40">
  </picture>
</h1>

Overlord is an observation deck: live, read-only feeds on a grid, for a second screen.

[![Container Image](https://img.shields.io/badge/ghcr.io-ethanc%2Foverlord-blue?style=flat-square&logo=docker&logoColor=white)](https://github.com/EthanC/Overlord/pkgs/container/overlord)
[![License](https://img.shields.io/badge/license-AGPL--3.0-blue?style=flat-square)](LICENSE)

<img src=".github/showcase.png" alt="The dashboard, Obsidian theme." width="100%">

</div>

## Features

- Widgets on a grid, added, moved and resized by dragging. A locked dashboard keeps its layout.
- Feeds fill as items arrive. An arrival does not move what is being read.
- X as a source: a search, the home timeline and trends.
- Posts shown whole: formatted text, galleries, videos, polls, stock cards, link previews and quoted posts, with a full-screen media viewer.
- A chime or a desktop notification on arrival, set per feed.
- Every tab and device showing the dashboard stays in step.
- Phones show one widget a screen, swiped between.
- Theme, widget spacing and corner rounding per dashboard. Title and icon per widget.
- One user, one dashboard.
- Self-hosted: one read-only container and a Postgres database.

## Setup

### Docker

Requires Docker with Compose. The image is `ghcr.io/ethanc/overlord:latest`, built from `main` for linux/amd64.

1. Save [`compose.yaml`](compose.yaml) and [`.env.example`](.env.example) to one folder. Rename `.env.example` to `.env`.
2. Set `POSTGRES_PASSWORD` in `.env`.
3. Run `docker compose up -d`.
4. Open <http://localhost:3333>.

All data is stored in Postgres, in `data/postgres` beside `compose.yaml`.

### Dashboard

- **Add widget**, on an empty dashboard, lists the widget types. After that, a click on an empty cell adds a widget there, and a drag across cells sets its area.
- A new widget shows the Demo source. The settings button in its header changes the source and its configuration.
- A widget is moved by its header and resized from its edges. A click on its title renames it. A click on its icon opens the icon picker.
- **Dashboard Settings**, in the sidebar, holds the theme, widget spacing, corner rounding and animations.
- **Lock dashboard**, in the sidebar, fixes the layout and hides the editing controls.
- The bell in a feed's header sets its notifications: **Off**, **Sound only** or **Desktop notification**. Desktop notifications require HTTPS or `localhost`.
- Phones show the widgets as laid out on a larger screen. The layout is not edited on a phone.

## Sources

| **Source** | **Widget** | **Shows** |
|---|---|---|
| Demo | Feed, List | Made-up posts and trends. No account needed. |
| X Search | Feed | Posts on X that match a search, latest or top. |
| X Home | Feed | The home timeline of the X account: Following or For You. |
| X Trending | List | What is trending on X: for the account, by category or in a place. |
| GitHub Activity | Feed | What the people and organizations a GitHub account follows are doing. |

### X

X has no free API for this. Overlord reads X as its website does, through [vladkens/twscrape](https://github.com/vladkens/twscrape), with the session cookies of one X account.

> [!CAUTION]
> Reading X this way is against its terms. X may limit or suspend the account used.

1. Log in to <https://x.com> in a browser.
2. Open the developer tools (F12), then **Application** (Chrome, Edge) or **Storage** (Firefox) > **Cookies** > `https://x.com`.
3. Copy the values of `auth_token` and `ct0` into `.env`, in double quotes:

   ```sh
   X_COOKIES="auth_token=0123abcd...; ct0=4567ef..."
   ```

4. Run `docker compose up -d`.

`X_COOKIES` is a password: whoever holds it can use the account. The session ends when it is logged out on X. The X widgets then report an error until the value is replaced.

- Every X widget draws on the one account's rate-limit. On **Auto**, the default, a widget refreshes as often as the rate-limit allows. An interval can be set instead. At the limit, widgets keep what they show, report it and resume when it resets.
- Widgets with the same search, or the same trends, share one feed.
- X is read only while the dashboard is open somewhere, a background tab included. Reading stops 1 minute after the last tab closes. It resumes when the dashboard is opened, reading back at most 100 posts.
- X Search takes a form or X's own search syntax, up to 500 characters. **Highlight matching text**, in a widget's settings, marks the search's words in its posts.
- X Home leaves out ads.
- A post in another language shows X's own translation into English, where X sends one with the post. A button on the post switches it between the translation and the original, and its tooltip names the language. A post seconds old has none yet; it takes one when a later refresh reads it again. **Translate Posts**, in Dashboard Settings, turns it off: posts then show as written, and the button shows the translation. **Copy post text** copies the text that shows.
- A post that names a stock or a coin by its cashtag shows X's card for it: the name, the price, the day's change and a chart of the day. The post's first such cashtag shows. The price is read from X when the card comes into view, once per ticker in 5 minutes, out of 50 such requests X allows in 15 minutes. At the limit, cards keep what they show. **Show stock cards**, in a widget's settings, turns it off.

### GitHub

GitHub Activity shows what GitHub's own home page does, for the account an access token belongs to.

1. Create a [fine-grained personal access token](https://github.com/settings/personal-access-tokens/new). Under **Repository access**, **Public repositories** is enough. No permissions are needed.
2. Put it in `.env`:

   ```sh
   GITHUB_TOKEN=github_pat_...
   ```

3. Run `docker compose up -d`.

`GITHUB_TOKEN` is a password. When it expires, the GitHub widgets report an error until it is replaced.

- Five switches, in a widget's settings, set what shows. **Stars**, **Repositories** and **Follows** are what the followed people star, create and fork and whom they follow, read every 5 minutes. **Releases** and **Repository activity** (issues and pull requests opened, closed, merged or reopened) are from the followed people and organizations, read every minute.
- GitHub may report a release, an issue or a pull request up to 6 hours late.
- GitHub gives a follow no date outside its website. Overlord finds follows by comparing who each person follows with the last read, and dates one when it is found. Follows from before a widget's first read do not show.
- Sponsorships and recommendations are not available outside GitHub's website.
- GitHub is read only while the dashboard is open somewhere, as X is.

## Configuration

The configuration is `.env`, beside `compose.yaml`.

| **Environment Variable** | **Description** | **Default** |
|---|---|---|
| `POSTGRES_PASSWORD` | Database password. Set before the first start. | `overlord` |
| `POSTGRES_USER` / `POSTGRES_DB` | Database user and name. | `overlord` |
| `PGHOST` / `PGUSER` / `PGPASSWORD` / `PGDATABASE` | The database connection. Left as in `.env.example`. | Required |
| `X_COOKIES` | Session cookies of the X account the [X sources](#x) read with. | N/A |
| `GITHUB_TOKEN` | Access token of the account the [GitHub source](#github) reads for. | N/A |
| `OVERLORD_FEED_RETENTION` | Items stored per feed. Older items are dropped as new ones arrive. | `500` |
| `OVERLORD_ALLOWED_HOSTS` | Host names Overlord is opened by, separated by commas. `*` allows any. | N/A |
| `OVERLORD_ALLOWED_ORIGINS` | Other origins allowed to open the WebSocket, separated by commas. Their hosts are allowed too. | N/A |
| `OVERLORD_LOG` | Log filter, such as `info,overlord=debug`. | `info,sqlx=warn` |

### Host Names and Reverse Proxies

Overlord refuses a request addressed to a host name it does not know, which stops DNS rebinding from a malicious website. IP addresses and `localhost` always pass. Any other name Overlord is opened by, such as `overlord.lan` or a reverse proxy's domain, goes in `OVERLORD_ALLOWED_HOSTS`.

A reverse proxy passes on WebSocket connections and the original `Host` header, or sets `X-Forwarded-Host`.

## Development

A Rust server and a SvelteKit web app. [AGENTS.md](AGENTS.md) holds the architecture, the local setup and the recipes for data sources and widget types.
