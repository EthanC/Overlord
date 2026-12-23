//! Domain types shared by the database layer, REST API and WebSocket protocol.
//!
//! Types marked `#[ts(export)]` are written to `web/src/lib/api/bindings/` by
//! `cargo test export_bindings`; never edit the generated files by hand.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};
use ts_rs::TS;
use uuid::Uuid;

/// Allowed length of the feed arrival animation, in ms. Must match `ARRIVAL_MS`
/// in `web/src/lib/dashboard/arrival.ts`, which a test below checks (and the
/// check on `dashboards.arrival_ms` in the schema).
pub const ARRIVAL_MS_MIN: i32 = 100;
pub const ARRIVAL_MS_MAX: i32 = 2000;

/// Rows of every dashboard's grid. The grid always fills the window's height,
/// so a widget must end at or above the last row. Must match `GRID_ROWS` in
/// `web/src/lib/grid/screen.ts`, which a test below checks.
pub const GRID_ROWS: i32 = 24;
/// The most columns a widget's layout may reach. A dashboard has no width of
/// its own: the web app shows as many columns as fit the screen it is on (12
/// for each default widget that fits, `screenColumns`), and a layout is in
/// those cells, counted from the left. This only bounds what is stored, at 16
/// default widgets side by side. Must match `MAX_COLUMNS` in
/// `web/src/lib/grid/screen.ts`, which a test below checks.
pub const GRID_MAX_COLUMNS: i32 = 192;

#[derive(Debug, Clone, Serialize, TS, sqlx::FromRow)]
#[ts(export)]
pub struct Dashboard {
    pub id: Uuid,
    pub name: String,
    pub position: i32,
    /// Whether the layout is locked: the web app then offers no adding, moving or resizing.
    pub locked: bool,
    /// Gap around each widget on the desktop grid.
    pub widget_margin: WidgetMargin,
    /// Corner rounding of each widget.
    pub widget_radius: WidgetRadius,
    /// Whether feed widgets slide new items in instead of showing them at once.
    pub animate_arrivals: bool,
    /// Length of the slide-in, in ms (`ARRIVAL_MS_MIN..=ARRIVAL_MS_MAX`).
    pub arrival_ms: i32,
    /// Whether animated images in feed galleries play on their own; otherwise
    /// they show a still frame until played.
    pub autoplay_animations: bool,
    /// Whether media a source marks as explicit shows blurred until it is
    /// clicked; otherwise it shows as any other.
    pub blur_explicit: bool,
    /// Whether a post that came with a translation shows it in place of its
    /// text at first; otherwise it shows as it was written. Either way the
    /// web app lets the reader switch a post between the two.
    pub translate_posts: bool,
    /// Colour theme of the web app while it shows this dashboard.
    pub theme: DashboardTheme,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Size of the gap around each widget on a dashboard. The web app maps each
/// level to pixels (`WIDGET_MARGIN_PX` in `web/src/lib/grid/constants.ts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum WidgetMargin {
    /// Widgets sit edge to edge.
    None,
    #[default]
    Small,
    Medium,
    Large,
}

/// Corner rounding of each widget on a dashboard. The web app maps each
/// level to pixels (`WIDGET_RADIUS` in `web/src/lib/grid/constants.ts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum WidgetRadius {
    /// Square corners.
    None,
    #[default]
    Small,
    Medium,
    Large,
}

/// Colour theme of a dashboard. The web app maps each to a set of colours
/// (`[data-theme]` in `web/src/app.css`, `DASHBOARD_THEMES` in
/// `web/src/lib/dashboard/theme.ts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[ts(export)]
pub enum DashboardTheme {
    /// Light or dark, following the system.
    System,
    /// Dark on pure black (for OLED screens), whatever the system asks for.
    /// What a dashboard starts on.
    #[default]
    Obsidian,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct DashboardDetail {
    pub dashboard: Dashboard,
    pub widgets: Vec<Widget>,
}

/// A widget's position and size, in grid cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GridLayout {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl GridLayout {
    /// Checks that the layout lies inside the grid: within its rows
    /// (`GRID_ROWS`) and the columns a layout may reach (`GRID_MAX_COLUMNS`).
    pub fn validate(&self) -> Result<(), String> {
        let (columns, rows) = (GRID_MAX_COLUMNS, GRID_ROWS);
        if self.x < 0 || self.y < 0 {
            return Err("layout x and y must be >= 0".into());
        }
        if self.w < 1 || self.h < 1 {
            return Err("layout w and h must be >= 1".into());
        }
        // `w >= 1` here, so the subtraction cannot overflow (unlike `x + w`).
        if self.w > columns || self.x > columns - self.w {
            return Err(format!("layout exceeds the {columns}-column grid"));
        }
        if self.h > rows || self.y > rows - self.h {
            return Err(format!("layout exceeds the {rows}-row grid"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Widget {
    pub id: Uuid,
    pub dashboard_id: Uuid,
    /// Front-end widget type id, e.g. `feed`.
    pub kind: String,
    pub title: String,
    /// Icon override, a name from the web app's widget icon set; empty uses the
    /// widget type's (or source's) default icon.
    pub icon: String,
    pub layout: GridLayout,
    /// Widget-type-specific display settings.
    pub settings: Value,
    /// The data feed backing this widget, if the widget type uses one.
    pub feed: Option<Feed>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A configured instance of a data source.
#[derive(Debug, Clone, Serialize, TS, sqlx::FromRow)]
#[ts(export)]
pub struct Feed {
    pub id: Uuid,
    /// Source id, e.g. `demo`.
    pub source: String,
    /// Source configuration, validated against the source's config schema.
    pub config: Value,
    /// The words and phrases the source finds the feed's items by, when it
    /// searches (`Source::match_terms`): what a widget may mark in an item's
    /// text. It is no column: `SourceRegistry::describe` fills it in where a
    /// widget goes to a client, and it is empty everywhere else.
    #[sqlx(skip)]
    pub match_terms: Vec<String>,
}

/// One entry of a feed.
#[derive(Debug, Clone, Serialize, Deserialize, TS, sqlx::FromRow)]
#[ts(export)]
pub struct FeedItem {
    pub id: i64,
    pub external_id: String,
    pub published_at: DateTime<Utc>,
    /// Source-defined body. Its shape is the source's payload type.
    #[ts(as = "Value")]
    pub payload: RawJson,
}

/// JSON kept as the text the database gave it. A feed item's payload goes from
/// the database to clients (a page of items, a pushed item) as it is, instead
/// of being parsed into a [`Value`] only to be written out again.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct RawJson(Box<RawValue>);

impl RawJson {
    /// The JSON text.
    pub fn get(&self) -> &str {
        self.0.get()
    }

    /// The JSON, parsed.
    pub fn to_value(&self) -> Value {
        serde_json::from_str(self.0.get()).expect("RawJson holds valid JSON")
    }
}

/// Reads any JSON value. Not the fast path (the server only writes items): it
/// goes by way of a [`Value`], because a `RawValue` cannot be read inside an
/// internally tagged enum such as `ServerMessage`.
impl<'de> Deserialize<'de> for RawJson {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        serde_json::value::to_raw_value(&value)
            .map(Self)
            .map_err(serde::de::Error::custom)
    }
}

impl sqlx::Type<sqlx::Postgres> for RawJson {
    fn type_info() -> sqlx::postgres::PgTypeInfo {
        <sqlx::types::Json<Value> as sqlx::Type<sqlx::Postgres>>::type_info()
    }

    fn compatible(ty: &sqlx::postgres::PgTypeInfo) -> bool {
        <sqlx::types::Json<Value> as sqlx::Type<sqlx::Postgres>>::compatible(ty)
    }
}

impl<'r> sqlx::Decode<'r, sqlx::Postgres> for RawJson {
    fn decode(value: sqlx::postgres::PgValueRef<'r>) -> Result<Self, sqlx::error::BoxDynError> {
        <Box<RawValue> as sqlx::Decode<sqlx::Postgres>>::decode(value).map(Self)
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct FeedItemsPage {
    /// Newest first.
    pub items: Vec<FeedItem>,
    /// Pass as `cursor` to fetch the next (older) page; `null` at the end.
    pub next_cursor: Option<String>,
}

/// Runtime state of a feed's source task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FeedState {
    /// No task is running for the feed.
    Idle,
    /// The task is (re)starting.
    Starting,
    /// The task is running and healthy.
    Ok,
    /// The task is running but gets nothing new for now, such as while a rate
    /// limit holds it. What the feed holds stays.
    Warning,
    /// The task failed and will be retried.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedStatus {
    pub state: FeedState,
    /// Human-readable detail, usually the last error.
    pub message: Option<String>,
    /// What clients count down to, if known: the next refresh (`ok`), the end
    /// of what holds the feed up (`warning`) or the next attempt (`error`).
    pub due_at: Option<DateTime<Utc>>,
    /// Since when the feed has had this state and message.
    pub updated_at: DateTime<Utc>,
}

impl FeedStatus {
    pub fn new(state: FeedState, message: Option<String>) -> Self {
        Self {
            state,
            message,
            due_at: None,
            updated_at: Utc::now(),
        }
    }

    pub fn due_at(mut self, due_at: Option<DateTime<Utc>>) -> Self {
        self.due_at = due_at;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(x: i32, y: i32, w: i32, h: i32) -> GridLayout {
        GridLayout { x, y, w, h }
    }

    #[test]
    fn raw_json_is_written_as_it_is_and_read_from_any_json() {
        // As the database sends a `jsonb`: its own spacing and key order.
        let text = r#"{"id": 1, "payload": {"b": [1, 2], "a": "caf\u00e9"}, "external_id": "x", "published_at": "2026-01-01T12:00:00Z"}"#;
        let item: FeedItem = serde_json::from_str(text).unwrap();
        assert_eq!(
            item.payload.to_value(),
            serde_json::json!({ "a": "café", "b": [1, 2] })
        );
        let written = serde_json::to_string(&item).unwrap();
        assert!(written.contains(item.payload.get()), "{written}");
        assert_eq!(
            serde_json::from_str::<Value>(&written).unwrap(),
            serde_json::from_str::<Value>(text).unwrap()
        );
    }

    #[test]
    fn layout_validation_accepts_the_grid_bounds() {
        let (columns, rows) = (GRID_MAX_COLUMNS, GRID_ROWS);
        assert!(layout(0, 0, columns, 1).validate().is_ok());
        assert!(layout(0, 0, 1, rows).validate().is_ok());
        assert!(layout(columns - 1, rows - 1, 1, 1).validate().is_ok());
    }

    #[test]
    fn layout_validation_rejects_out_of_range_values_without_overflowing() {
        let (columns, rows) = (GRID_MAX_COLUMNS, GRID_ROWS);
        assert!(layout(-1, 0, 1, 1).validate().is_err());
        assert!(layout(0, -1, 1, 1).validate().is_err());
        assert!(layout(0, 0, 0, 1).validate().is_err());
        assert!(layout(0, 0, 1, 0).validate().is_err());
        assert!(layout(columns, 0, 1, 1).validate().is_err());
        assert!(layout(0, 0, columns + 1, 1).validate().is_err());
        assert!(layout(i32::MAX, 0, 1, 1).validate().is_err());
        assert!(layout(1, 0, i32::MAX, 1).validate().is_err());
        assert!(layout(0, i32::MAX, 1, 1).validate().is_err());
        assert!(layout(0, 0, 1, rows + 1).validate().is_err());
        assert!(layout(0, rows, 1, 1).validate().is_err());
        assert!(layout(0, 1, 1, rows).validate().is_err());
        assert!(layout(0, 1, 1, i32::MAX).validate().is_err());
    }

    /// The web app keeps its own copy of the grid's bounds and of the arrival
    /// range: it lays widgets out and draws the speed slider without asking
    /// the server. Its files are read here, so a change to one copy alone
    /// fails.
    #[test]
    fn the_web_app_has_the_same_grid_bounds_and_arrival_range() {
        let grid = include_str!("../../web/src/lib/grid/screen.ts");
        for constant in [
            format!("export const GRID_ROWS = {GRID_ROWS};"),
            format!("export const MAX_COLUMNS = {GRID_MAX_COLUMNS};"),
        ] {
            assert!(
                grid.contains(&constant),
                "web/src/lib/grid/screen.ts has no `{constant}`"
            );
        }

        let arrival = include_str!("../../web/src/lib/dashboard/arrival.ts");
        let range = format!("ARRIVAL_MS = {{ min: {ARRIVAL_MS_MIN}, max: {ARRIVAL_MS_MAX},");
        assert!(
            arrival.contains(&range),
            "web/src/lib/dashboard/arrival.ts has no `{range}`"
        );
    }

    /// Rows split into 2, 3, 4 or 6 equal widgets; so does every screen's
    /// columns, which come 12 to a default widget.
    #[test]
    fn the_grid_splits_into_equal_widgets() {
        for across in [2, 3, 4, 6] {
            assert_eq!(GRID_ROWS % across, 0, "rows / {across}");
        }
        assert_eq!(GRID_MAX_COLUMNS % 12, 0);
    }
}
