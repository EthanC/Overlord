//! Stock cards: a traded asset an item names (a share, a fund, a currency),
//! shown inside it as a card with the asset's logo, name and ticker, and, when
//! the source can tell them, its price, its change over the day and a chart of
//! the day's prices. A source that knows which asset an item is about puts it
//! in its payload as `stock: Option<FeedStock>`; the web app shows it below the
//! item's text and gallery (`web/src/lib/sources/kit/StockCard.svelte`).
//! `GenericItem` does so for any payload with such a `stock` field.
//!
//! A price is stale within minutes, so a stored item holds none. A source
//! that can tell prices registers a [`StockResolver`]
//! (`SourceRegistry::register_stocks`) and names it in the stock
//! ([`FeedStock::quotes`]); the card asks `GET /api/v1/stocks/<resolver>/<symbol>`
//! (`api/stocks.rs`) when it is shown, and again while it stays shown. So
//! nothing is asked upstream for a card nobody sees.

use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FeedImage;

/// Longest symbol there is, in characters. Keep in step with `MAX_STOCK_SYMBOL`
/// in `web/src/lib/sources/kit/stock.ts`.
pub const MAX_STOCK_SYMBOL: usize = 12;

/// Longest name the web app shows, in characters; it cuts longer ones short.
/// Keep in step with `MAX_STOCK_NAME` in `web/src/lib/sources/kit/stock.ts`.
pub const MAX_STOCK_NAME: usize = 80;

/// The most prices a [`StockQuote`] holds for its chart: a day in steps of
/// five minutes is 288.
pub const MAX_STOCK_POINTS: usize = 500;

/// `symbol` as a ticker symbol is written, in capitals, or `None` when it can
/// be none: a letter or a digit, then letters, digits, `.` and `_` (`BRK.B`),
/// [`MAX_STOCK_SYMBOL`] characters at most, all ASCII. What a
/// [`StockResolver`] is asked about comes from a request's path, so this is
/// checked before anything is asked upstream.
pub fn stock_symbol(symbol: &str) -> Option<String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'_';
    let bytes = symbol.as_bytes();
    let starts = bytes.first().is_some_and(u8::is_ascii_alphanumeric);
    (starts && bytes.len() <= MAX_STOCK_SYMBOL && bytes.iter().copied().all(plain))
        .then(|| symbol.to_ascii_uppercase())
}

/// A traded asset an item names. Its text is plain text, never HTML. One
/// whose `symbol` is no ticker symbol ([`stock_symbol`]) is not shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedStock {
    /// The ticker symbol, without a `$`: `SPCX`.
    pub symbol: String,
    /// What the symbol stands for: the company, the fund, the currency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// A page about the asset (`http(s)`); the card opens it in a new tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// The asset's logo, a small square picture, when the source knows it
    /// with the item (a [`StockQuote`] may bring one instead); the symbol's
    /// first letters show without one, or when it does not load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub logo: Option<FeedImage>,
    /// The name of the [`StockResolver`] that tells the asset's price; the
    /// card shows no price and no chart without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quotes: Option<String>,
}

impl FeedStock {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            name: None,
            url: None,
            logo: None,
            quotes: None,
        }
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn logo(mut self, logo: FeedImage) -> Self {
        self.logo = Some(logo);
        self
    }

    /// Names the [`StockResolver`] the card asks for the price (the name it
    /// is registered under).
    pub fn quotes(mut self, resolver: impl Into<String>) -> Self {
        self.quotes = Some(resolver.into());
        self
    }
}

/// What an asset trades at, as a [`StockResolver`] found it: the answer of
/// `GET /stocks/{resolver}/{symbol}`. Each part is left out when upstream did
/// not tell it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StockQuote {
    /// The last price, in `currency`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub price: Option<f64>,
    /// The currency of the price, as its ISO 4217 code (`USD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub currency: Option<String>,
    /// How far the price moved over the last day, in percent: `-0.94`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub change_percent: Option<f64>,
    /// The day's prices, oldest first and evenly apart: the card's chart. At
    /// most [`MAX_STOCK_POINTS`]; empty when upstream has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<f64>>")]
    pub points: Vec<f64>,
    /// The asset's logo, when upstream tells it with the price and not with
    /// the item: the card shows it in place of the stock's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub logo: Option<FeedImage>,
}

impl StockQuote {
    /// The quote with only what can be shown: finite numbers, a price and
    /// prices above zero, a currency that can be a code, and the newest
    /// [`MAX_STOCK_POINTS`] of the chart.
    pub fn shown(self) -> Self {
        let amount = |price: &f64| price.is_finite() && *price > 0.0;
        let mut points: Vec<f64> = self.points.into_iter().filter(amount).collect();
        if points.len() > MAX_STOCK_POINTS {
            points.drain(..points.len() - MAX_STOCK_POINTS);
        }
        let code = |code: &String| code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase());
        Self {
            price: self.price.filter(amount),
            currency: self.currency.filter(code),
            change_percent: self.change_percent.filter(|change| change.is_finite()),
            points,
            logo: self.logo,
        }
    }

    /// Whether there is anything of it to show.
    pub fn is_empty(&self) -> bool {
        self.price.is_none()
            && self.change_percent.is_none()
            && self.points.is_empty()
            && self.logo.is_none()
    }
}

/// Tells what assets trade at, for the stock cards of a source's items.
#[async_trait]
pub trait StockResolver: Send + Sync + 'static {
    /// What `symbol` trades at now. `symbol` comes from a request's path: it
    /// is a ticker symbol in capitals ([`stock_symbol`]), and otherwise
    /// anything. Fails when upstream cannot be asked at all.
    async fn quote(&self, symbol: &str) -> anyhow::Result<Quoted>;
}

/// What a [`StockResolver`] found.
#[derive(Debug, Clone, PartialEq)]
pub enum Quoted {
    Quote(StockQuote),
    /// Upstream knows no such asset, or nothing of what it trades at.
    Nothing,
    /// Upstream's rate limit holds, for about `retry_after` if known.
    Busy {
        retry_after: Option<Duration>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        let stock = FeedStock::new("SPCX");
        assert_eq!(
            serde_json::to_value(&stock).unwrap(),
            json!({"symbol": "SPCX"})
        );

        let stock = FeedStock::new("SPCX")
            .name("SpaceX")
            .url("https://example.com/stocks/SPCX")
            .logo(FeedImage::new("https://example.com/spcx.png").size(128, 128))
            .quotes("demo");
        assert_eq!(
            serde_json::to_value(&stock).unwrap(),
            json!({
                "symbol": "SPCX",
                "name": "SpaceX",
                "url": "https://example.com/stocks/SPCX",
                "logo": {"url": "https://example.com/spcx.png", "width": 128, "height": 128},
                "quotes": "demo"
            })
        );
        let back: FeedStock = serde_json::from_value(json!({"symbol": "SPCX"})).unwrap();
        assert_eq!(back, FeedStock::new("SPCX"));
    }

    #[test]
    fn a_symbol_is_plain_and_short() {
        assert_eq!(stock_symbol("SPCX").as_deref(), Some("SPCX"));
        assert_eq!(stock_symbol("spcx").as_deref(), Some("SPCX"));
        assert_eq!(stock_symbol("BRK.B").as_deref(), Some("BRK.B"));
        assert_eq!(stock_symbol("1INCH").as_deref(), Some("1INCH"));
        for none in [
            "",
            ".B",
            "_A",
            "A/B",
            "A B",
            "$SPCX",
            "ÅBC",
            "ABCDEFGHIJKLM",
        ] {
            assert_eq!(stock_symbol(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_quote_shows_only_what_makes_sense() {
        let quote = StockQuote {
            price: Some(150.35),
            currency: Some("USD".into()),
            change_percent: Some(-0.94),
            points: vec![1.0, f64::NAN, 2.0, -3.0, 0.0, 4.0],
            logo: Some(FeedImage::new("https://example.com/spcx.png").size(128, 128)),
        };
        let shown = quote.shown();
        assert_eq!(shown.points, [1.0, 2.0, 4.0]);
        assert_eq!(
            serde_json::to_value(&shown).unwrap(),
            json!({
                "price": 150.35, "currency": "USD", "change_percent": -0.94,
                "points": [1.0, 2.0, 4.0],
                "logo": {"url": "https://example.com/spcx.png", "width": 128, "height": 128}
            })
        );

        let odd = StockQuote {
            price: Some(f64::INFINITY),
            currency: Some("dollars".into()),
            change_percent: Some(f64::NAN),
            points: (0..MAX_STOCK_POINTS + 10).map(|n| n as f64 + 1.0).collect(),
            logo: None,
        }
        .shown();
        assert_eq!(
            (odd.price, &odd.currency, odd.change_percent),
            (None, &None, None)
        );
        // The newest are kept.
        assert_eq!(odd.points.len(), MAX_STOCK_POINTS);
        assert_eq!(odd.points[0], 11.0);
        assert!(!odd.is_empty());
        assert!(StockQuote::default().is_empty());
        assert_eq!(
            serde_json::to_value(StockQuote::default()).unwrap(),
            json!({})
        );
    }
}
