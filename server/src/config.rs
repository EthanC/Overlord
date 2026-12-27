//! Runtime configuration, read from environment variables.

use std::{
    env,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
};

use anyhow::{Context, bail};
use sqlx::postgres::PgConnectOptions;

#[derive(Debug, Clone)]
pub struct Config {
    /// Postgres connection string (`DATABASE_URL`). When unset, the connection
    /// is configured from the libpq variables `PGHOST`, `PGPORT`, `PGUSER`,
    /// `PGPASSWORD` and `PGDATABASE`, which need no URL encoding. A secret: it
    /// holds the password.
    pub database_url: Option<Secret>,
    /// Address to listen on (`OVERLORD_LISTEN`, default `127.0.0.1:8080`).
    pub listen: SocketAddr,
    /// Directory holding the built web app (`OVERLORD_WEB_DIR`): SvelteKit's
    /// `adapter-node` output, with the page renderer `index.js` and the static
    /// files in `client/`. When unset the server only serves the API; in
    /// development Vite serves the front-end.
    pub web_dir: Option<PathBuf>,
    /// The Node.js executable that runs the page renderer (`OVERLORD_NODE`,
    /// default `node`, looked up on `PATH`).
    pub node: PathBuf,
    /// Maximum number of items kept per feed (`OVERLORD_FEED_RETENTION`, default 500).
    pub feed_retention: i64,
    /// Maximum Postgres pool size (`OVERLORD_DB_MAX_CONNECTIONS`, default 10).
    pub db_max_connections: u32,
    /// Extra browser origins allowed to open the WebSocket
    /// (`OVERLORD_ALLOWED_ORIGINS`, comma-separated, e.g. `https://overlord.example`).
    /// Same-origin requests are always allowed.
    pub allowed_origins: Vec<String>,
    /// Host names the API answers to (`OVERLORD_ALLOWED_HOSTS`, comma-separated),
    /// in addition to IP addresses, `localhost` and the hosts of
    /// `OVERLORD_ALLOWED_ORIGINS`. Guards against DNS rebinding; `*` allows any.
    pub allowed_hosts: AllowedHosts,
    /// Directories of Python packages for the embedded interpreter
    /// (`OVERLORD_PYTHON_PATH`, separated like `PATH`), such as a virtual
    /// environment's `site-packages`. The X sources need twscrape there.
    pub python_path: Vec<PathBuf>,
    /// Session cookies of the X account the X sources read with (`X_COOKIES`):
    /// `auth_token=...; ct0=...`. Without them those sources report an error.
    pub x_cookies: Option<Secret>,
    /// Access token of the GitHub account the GitHub source reads for
    /// (`GITHUB_TOKEN`). Without it that source reports an error.
    pub github_token: Option<Secret>,
}

/// A credential from the environment. Its `Debug` output hides the value, so
/// it cannot end up in a log by way of [`Config`].
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The value itself. Keep it out of logs and error messages.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let database_url = optional("DATABASE_URL").map(Secret::new);
        if database_url.is_none() && optional("PGHOST").is_none() {
            bail!("set DATABASE_URL, or PGHOST (with PGUSER, PGPASSWORD and PGDATABASE)");
        }

        let listen = optional("OVERLORD_LISTEN")
            .unwrap_or_else(|| "127.0.0.1:8080".to_owned())
            .parse()
            .context("OVERLORD_LISTEN must be a socket address such as 0.0.0.0:8080")?;

        if optional("OVERLORD_STATIC_DIR").is_some() {
            bail!(
                "OVERLORD_STATIC_DIR is gone: the web app is rendered on the server now; \
                 set OVERLORD_WEB_DIR to the web app's build directory instead"
            );
        }
        let web_dir = optional("OVERLORD_WEB_DIR").map(PathBuf::from);
        if let Some(dir) = &web_dir
            && !(dir.join("index.js").is_file() && dir.join("client").is_dir())
        {
            bail!(
                "OVERLORD_WEB_DIR ({}) does not hold a built web app (index.js and client/)",
                dir.display()
            );
        }
        let node = optional("OVERLORD_NODE").map_or_else(|| PathBuf::from("node"), PathBuf::from);

        let feed_retention = parse_or("OVERLORD_FEED_RETENTION", 500)?;
        if feed_retention < 1 {
            bail!("OVERLORD_FEED_RETENTION must be at least 1");
        }

        let db_max_connections = parse_or("OVERLORD_DB_MAX_CONNECTIONS", 10)?;

        let allowed_origins: Vec<String> = optional("OVERLORD_ALLOWED_ORIGINS")
            .map(|v| {
                v.split(',')
                    .map(|o| o.trim().trim_end_matches('/').to_ascii_lowercase())
                    .filter(|o| !o.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let allowed_hosts = AllowedHosts::new(
            optional("OVERLORD_ALLOWED_HOSTS").as_deref().unwrap_or(""),
            &allowed_origins,
        );

        let python_path = env::var_os("OVERLORD_PYTHON_PATH")
            .map(|paths| {
                env::split_paths(&paths)
                    .filter(|path| !path.as_os_str().is_empty())
                    .collect()
            })
            .unwrap_or_default();

        Ok(Self {
            database_url,
            listen,
            web_dir,
            node,
            feed_retention,
            db_max_connections,
            allowed_origins,
            allowed_hosts,
            python_path,
            x_cookies: optional("X_COOKIES").map(Secret::new),
            github_token: optional("GITHUB_TOKEN").map(Secret::new),
        })
    }

    /// Postgres connection options from `DATABASE_URL` or the `PG*` variables.
    pub fn connect_options(&self) -> anyhow::Result<PgConnectOptions> {
        match &self.database_url {
            Some(url) => url.expose().parse().context(
                "DATABASE_URL is not a valid connection URL; percent-encode special characters \
                 in the password, or use PGHOST/PGUSER/PGPASSWORD/PGDATABASE instead",
            ),
            None => Ok(PgConnectOptions::new()),
        }
    }
}

/// The `Host` values the API accepts. A browser only sends a host name it
/// resolved itself, so an unknown name means the page may come from a
/// DNS-rebinding attacker rather than from Overlord.
#[derive(Debug, Clone, Default)]
pub struct AllowedHosts {
    any: bool,
    names: Vec<String>,
}

impl AllowedHosts {
    /// `list` is comma-separated host names (no port); `*` allows every host.
    /// The hosts of `origins` (`scheme://host[:port]`) are allowed too.
    pub fn new(list: &str, origins: &[String]) -> Self {
        let mut hosts = Self::default();
        for entry in list.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            if entry == "*" {
                hosts.any = true;
            } else {
                hosts.names.push(host_name(entry).to_ascii_lowercase());
            }
        }
        for origin in origins {
            let authority = origin.split_once("://").map_or(origin.as_str(), |(_, a)| a);
            hosts.names.push(host_name(authority).to_ascii_lowercase());
        }
        hosts
    }

    /// Allows any host (tests, or `OVERLORD_ALLOWED_HOSTS=*`).
    pub fn any() -> Self {
        Self {
            any: true,
            names: Vec::new(),
        }
    }

    /// Whether a `Host` header value (`name[:port]`) is allowed. IP addresses
    /// and `localhost` always are: rebinding needs a name the attacker controls.
    pub fn allows(&self, host: &str) -> bool {
        if self.any {
            return true;
        }
        // Checked on every request, so without allocating.
        let name = host_name(host.trim()).trim_end_matches('.');
        if name.is_empty() {
            return false;
        }
        const LOCAL: &[u8] = b".localhost";
        let bytes = name.as_bytes();
        name.parse::<IpAddr>().is_ok()
            || name.eq_ignore_ascii_case("localhost")
            || (bytes.len() >= LOCAL.len()
                && bytes[bytes.len() - LOCAL.len()..].eq_ignore_ascii_case(LOCAL))
            || self
                .names
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(name))
    }
}

/// The host part of `host[:port]` or `[ipv6]:port`, without brackets.
fn host_name(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        return rest.split_once(']').map_or(rest, |(ip, _)| ip);
    }
    match authority.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => authority,
    }
}

fn optional(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn parse_or<T: std::str::FromStr>(key: &str, default: T) -> anyhow::Result<T>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match optional(key) {
        Some(v) => v.parse().with_context(|| format!("{key} is invalid")),
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_allow_ips_localhost_and_configured_names() {
        let hosts = AllowedHosts::new(
            "overlord.lan, Dash.Example.com",
            &["https://proxy.example:8443".to_owned()],
        );
        for host in [
            "127.0.0.1:8080",
            "192.168.1.20",
            "[::1]:8080",
            "localhost:5173",
            "app.localhost",
            "App.LocalHost:8080",
            "LOCALHOST",
            "Overlord.LAN:8080",
            "overlord.lan:8080",
            "dash.example.com",
            "proxy.example",
            "overlord.lan.",
        ] {
            assert!(hosts.allows(host), "{host} should be allowed");
        }
        for host in [
            "evil.example:8080",
            "overlord.lan.evil.example",
            "notlocalhost",
            "",
            ":8080",
        ] {
            assert!(!hosts.allows(host), "{host} should be rejected");
        }
    }

    #[test]
    fn secrets_stay_out_of_debug_output() {
        let secret = Secret::new("auth_token=abc; ct0=def");
        assert_eq!(format!("{secret:?}"), "Secret(..)");
        assert_eq!(secret.expose(), "auth_token=abc; ct0=def");
    }

    #[test]
    fn the_database_password_stays_out_of_debug_output() {
        let config = Config {
            database_url: Some(Secret::new("postgres://overlord:hunter2@db/overlord")),
            listen: "127.0.0.1:0".parse().unwrap(),
            web_dir: None,
            node: "node".into(),
            feed_retention: 500,
            db_max_connections: 10,
            allowed_origins: Vec::new(),
            allowed_hosts: AllowedHosts::default(),
            python_path: Vec::new(),
            x_cookies: None,
            github_token: None,
        };
        assert!(!format!("{config:?}").contains("hunter2"));
        assert!(config.connect_options().is_ok());
    }

    #[test]
    fn wildcard_allows_any_host() {
        assert!(AllowedHosts::new("*", &[]).allows("evil.example"));
        assert!(AllowedHosts::any().allows("evil.example"));
    }
}
