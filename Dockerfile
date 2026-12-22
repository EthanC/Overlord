# syntax=docker/dockerfile:1

# The server embeds CPython (the X sources run twscrape in it), so the `server`,
# `python` and runtime stages must share one Alpine release: the binary links
# that release's libpython, and the packages are installed for its Python.
ARG ALPINE=3.25

# ---- Web: build the SvelteKit app (adapter-node) into /web/build ----
FROM node:26-alpine AS web
WORKDIR /web
RUN npm install --global --no-fund --no-audit pnpm@12.30.1
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
RUN --mount=type=cache,id=pnpm-store,target=/root/.local/share/pnpm/store \
	pnpm install --frozen-lockfile --ignore-scripts
COPY web/ ./
# Every dependency is bundled into the build, which needs no node_modules; its
# modules are ES modules, which Node learns from the package.json beside them.
RUN pnpm build && echo '{ "type": "module" }' > build/package.json

# ---- Server: musl release binary, linked dynamically ----
FROM rust:1-alpine${ALPINE} AS server
# C toolchain + cmake for aws-lc-sys (TLS crypto provider); python3-dev for PyO3.
RUN apk add --no-cache build-base cmake python3-dev
# Rust links musl statically by default, and a static binary cannot load
# Python's C extension modules (no dlopen).
ENV RUSTFLAGS="-C target-feature=-crt-static"
WORKDIR /server
COPY server/ ./
RUN --mount=type=cache,id=cargo-registry,target=/usr/local/cargo/registry \
	--mount=type=cache,id=cargo-target-dynamic,target=/server/target \
	cargo build --release --locked \
	&& cp target/release/overlord /overlord

# ---- Python: twscrape and its dependencies into /python ----
FROM alpine:${ALPINE} AS python
RUN apk add --no-cache python3 py3-pip
COPY server/python/requirements.txt /requirements.txt
# Pinned by hash, wheels only (nothing is compiled or run from a source package).
RUN pip install --no-cache-dir --require-hashes --only-binary=:all: --no-compile \
		--target /python -r /requirements.txt \
	&& python3 -m compileall -q /python

# ---- Runtime ----
FROM alpine:${ALPINE}
# python3 brings libpython; libgcc is what a dynamically linked Rust binary needs;
# nodejs runs the web app's page renderer, which the server starts.
RUN apk add --no-cache ca-certificates tzdata python3 libgcc nodejs
COPY --from=server /overlord /usr/local/bin/overlord
COPY --from=python /python /app/python
COPY --from=web /web/build /app/web

# Overlord runs as any UID/GID (compose `user:`) on a read-only root. The X
# sources keep twscrape's account file in /tmp, which must be writable (a
# tmpfs in compose.yaml).
USER 1000:1000
ENV OVERLORD_LISTEN=0.0.0.0:8080 \
	OVERLORD_WEB_DIR=/app/web \
	OVERLORD_LOG=info,sqlx=warn \
	OVERLORD_PYTHON_PATH=/app/python \
	PYTHONDONTWRITEBYTECODE=1 \
	HOME=/tmp
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
	CMD wget -qO- http://127.0.0.1:8080/api/v1/health || exit 1
ENTRYPOINT ["/usr/local/bin/overlord"]
