//! The assets X's cashtags name. X marks a cashtag it knows an asset by (a
//! share, a fund, a currency) and sends the asset's name with the post;
//! [`card`] makes the post's stock card of the first. What the asset trades
//! at X tells only when asked, one request an asset, so a post stores none:
//! its card names the resolver [`XStocks`]
//! ([`crate::sources::StockResolver`]), which asks when the card is shown
//! ([`super::XApi::stock`]), and [`quote`] reads what X answers.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::{StockOutcome, XApi, tweet};
use crate::sources::{FeedImage, FeedStock, Quoted, StockQuote, StockResolver, stock_symbol};

/// The name [`XStocks`] is registered under.
pub const RESOLVER: &str = "x";

/// The longest ticker taken for one on X's word alone ([`is_ticker`]), without
/// what follows a `.` or a `_` (the `F` of `ES_F`).
const MAX_BARE_TICKER: usize = 6;

/// The stock card of a post whose cashtags name `stocks`: the first that
/// is a ticker in the post's `text` ([`is_ticker`]) and can be asked about. X's own card is of one asset too. It opens X's search
/// for the cashtag, as a click on the cashtag does on X.
pub(super) fn card(stocks: &[tweet::Stock], text: &str) -> Option<FeedStock> {
    let mut tickers = stocks.iter().filter(|stock| is_ticker(stock, text));
    tickers.find_map(|stock| {
        let symbol = stock_symbol(&stock.symbol)?;
        let card = FeedStock::new(&symbol)
            .url(format!(
                "https://x.com/search?q=%24{symbol}&src=cashtag_click"
            ))
            .quotes(RESOLVER);
        let name = stock.name.as_deref().map(str::trim).unwrap_or_default();
        Some(if name.is_empty() {
            card
        } else {
            card.name(name)
        })
    })
}

/// Whether `stock` is an asset, and not a word spelled with a `$` that X took
/// for a cashtag, such as the band "$uicideboy$". X names nearly every asset
/// it knows, so one with a name is. One without may still be real (an index:
/// `$SPX`, `$VIX`), unless it is too long for a ticker or `text` only ever has
/// it with a `$` at its end too.
fn is_ticker(stock: &tweet::Stock, text: &str) -> bool {
    if stock
        .name
        .as_deref()
        .is_some_and(|name| !name.trim().is_empty())
    {
        return true;
    }
    let base = stock.symbol.split(['.', '_']).next().unwrap_or_default();
    if base.chars().count() > MAX_BARE_TICKER {
        return false;
    }
    let text = text.to_ascii_uppercase();
    let cashtag = format!("${}", stock.symbol.to_ascii_uppercase());
    let mut ends = text
        .match_indices(&cashtag)
        .map(|(at, _)| &text[at + cashtag.len()..])
        // A longer word that starts the same is another one.
        .filter(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        .peekable();
    // Not found, the text says nothing against it.
    ends.peek().is_none() || ends.any(|rest| !closes(rest))
}

/// Whether `rest`, what follows a cashtag, starts with a `$` that belongs to
/// it: one that starts no cashtag or amount of its own (`$SPX$VIX`).
fn closes(rest: &str) -> bool {
    rest.strip_prefix('$')
        .is_some_and(|after| !after.starts_with(char::is_alphanumeric))
}

/// What X tells of an asset when asked, as the bridge passes it on (its
/// `stock`): X's `quote` of the asset, the address of its logo and the day's
/// prices. Read leniently, as a post is: what cannot be read is left out.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Told {
    #[serde(deserialize_with = "lenient")]
    quote: Option<ToldQuote>,
    #[serde(deserialize_with = "lenient")]
    logo: Option<String>,
    #[serde(deserialize_with = "lenient")]
    points: Option<Vec<Value>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ToldQuote {
    #[serde(deserialize_with = "lenient")]
    price: Option<Money>,
    #[serde(deserialize_with = "lenient")]
    change_24h_percent: Option<f64>,
}

/// An amount as X sends it: whole `units` (a string of a number, or a
/// number) and `nanos`, billionths of one.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Money {
    #[serde(deserialize_with = "lenient")]
    currency_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    units: Option<Value>,
    #[serde(deserialize_with = "lenient")]
    nanos: Option<f64>,
}

impl Money {
    fn amount(&self) -> Option<f64> {
        let units = match self.units.as_ref() {
            Some(Value::String(units)) => units.trim().parse().ok()?,
            Some(Value::Number(units)) => units.as_f64()?,
            // X leaves out what is zero.
            None if self.nanos.is_some() => 0.0,
            _ => return None,
        };
        Some(units + self.nanos.unwrap_or_default() / 1e9)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Point {
    #[serde(deserialize_with = "lenient")]
    timestamp: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    price: Option<Money>,
}

/// A part that cannot be read is none: it must not cost the rest.
fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    Ok(serde_json::from_value(Value::deserialize(deserializer)?).ok())
}

/// What the bridge's `stock` says the asset trades at, or `None` when it says
/// nothing that can be shown.
pub(super) fn quote(told: Value) -> Option<StockQuote> {
    let told: Told = serde_json::from_value(told).ok()?;
    let mut points: Vec<(f64, f64)> = told
        .points
        .unwrap_or_default()
        .into_iter()
        .filter_map(|point| {
            let point: Point = serde_json::from_value(point).ok()?;
            Some((point.timestamp?, point.price?.amount()?))
        })
        .collect();
    // Oldest first, whatever order X sends them in.
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let quote = told.quote.unwrap_or_default();
    let quote = StockQuote {
        price: quote.price.as_ref().and_then(Money::amount),
        currency: quote.price.and_then(|price| price.currency_code),
        change_percent: quote.change_24h_percent,
        points: points.into_iter().map(|(_, price)| price).collect(),
        // X is trusted for an address, not for what kind.
        logo: told
            .logo
            .filter(|url| url.starts_with("https://"))
            .map(FeedImage::new),
    }
    .shown();
    (!quote.is_empty()).then_some(quote)
}

/// Tells what the assets of X's stock cards trade at.
pub struct XStocks {
    api: Arc<dyn XApi>,
}

impl XStocks {
    pub fn new(api: Arc<dyn XApi>) -> Self {
        Self { api }
    }
}

#[async_trait]
impl StockResolver for XStocks {
    async fn quote(&self, symbol: &str) -> anyhow::Result<Quoted> {
        let Some(symbol) = stock_symbol(symbol) else {
            return Ok(Quoted::Nothing);
        };
        Ok(match self.api.stock(&symbol).await? {
            StockOutcome::Quote(quote) => Quoted::Quote(quote),
            StockOutcome::Missing => Quoted::Nothing,
            StockOutcome::RateLimited { retry_after } => Quoted::Busy { retry_after },
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn stock(symbol: &str, name: Option<&str>) -> tweet::Stock {
        tweet::Stock {
            symbol: symbol.into(),
            name: name.map(Into::into),
        }
    }

    #[test]
    fn a_card_is_of_the_first_asset_that_can_be_asked_about() {
        assert_eq!(card(&[], ""), None);
        let stocks = [
            stock("../SPCX", Some("Odd")),
            stock("spcx", Some(" SpaceX ")),
            stock("TSLA", Some("Tesla Inc")),
        ];
        let card = card(&stocks, "$spcx and $TSLA").unwrap();
        assert_eq!(
            serde_json::to_value(&card).unwrap(),
            json!({
                "symbol": "SPCX",
                "name": "SpaceX",
                "url": "https://x.com/search?q=%24SPCX&src=cashtag_click",
                "quotes": "x"
            })
        );
        // Without a name, the symbol alone.
        let bare = super::card(&[stock("BRK.B", None)], "$BRK.B").unwrap();
        assert_eq!((bare.symbol.as_str(), bare.name), ("BRK.B", None));
    }

    #[test]
    fn a_word_spelled_with_a_dollar_sign_is_no_asset() {
        let shown = |symbol: &str, name: Option<&str>, text: &str| {
            card(&[stock(symbol, name)], text).is_some()
        };
        // X marks the band as a cashtag, and names no asset for it.
        assert!(!shown(
            "uicideboy",
            None,
            "1 year ago today, $uicideboy$ released"
        ));
        assert!(!shown("uicideBoy", None, "$uicideBoy's best"));
        assert!(!shown("hort", None, "$HORT$, $hort$"));
        // Real ones that X does not name either.
        assert!(shown("SPX", None, "$SPX rips"));
        assert!(shown("vix", None, "$VIX$SPX, $5"));
        assert!(shown("es_f", None, "long $es_f"));
        assert!(shown("SPX", None, "$SPX$ then $SPX"));
        assert!(!shown("SPX", None, "$SPX$ $SPXW"));
        // A text that does not have it says nothing against it.
        assert!(shown("SPX", None, ""));
        // One X names is an asset, however it is written.
        assert!(shown("NVDA", Some("Nvidia Corp"), "$NVDA$"));
        assert!(shown("BITCOIN", Some("Bitcoin"), "$BITCOIN"));
        // The next cashtag gets the card.
        let both = [stock("uicideboy", None), stock("TSLA", Some("Tesla Inc"))];
        let card = card(&both, "$uicideboy$ in my $TSLA").unwrap();
        assert_eq!(card.symbol, "TSLA");
    }

    #[test]
    fn reads_what_x_tells_of_an_asset() {
        let quote = quote(json!({
            "quote": {
                "change_24h_percent": -0.9356,
                "market_cap": {"currency_code": "USD", "nanos": 0, "units": "2061198066425"},
                "price": {"currency_code": "USD", "nanos": 349999999, "units": "150"}
            },
            "logo": "https://abs.twimg.com/finance/v1/stock/SPCX.png",
            "points": [
                {"timestamp": 1797930600000u64, "price": {"nanos": 500000000, "units": "151"}},
                {"timestamp": 1797930000000u64, "price": {"currency_code": "USD", "units": "150"}},
                {"timestamp": 1797930300000u64, "price": {"nanos": 250000000}},
                {"timestamp": "soon", "price": {"units": "1"}},
                {"timestamp": 1797930900000u64, "price": null},
                "odd"
            ]
        }))
        .unwrap();
        assert!((quote.price.unwrap() - 150.35).abs() < 1e-6);
        assert_eq!(quote.currency.as_deref(), Some("USD"));
        assert_eq!(quote.change_percent, Some(-0.9356));
        // Oldest first; what is no price at a time is left out.
        assert_eq!(quote.points, [150.0, 0.25, 151.5]);
        assert_eq!(
            quote.logo.unwrap().url,
            "https://abs.twimg.com/finance/v1/stock/SPCX.png"
        );
    }

    #[test]
    fn what_x_tells_oddly_is_left_out() {
        // A price alone is a quote.
        let bare = quote(json!({"quote": {"price": {"units": 47135}}})).unwrap();
        assert_eq!(bare.price, Some(47135.0));
        assert_eq!((bare.currency, bare.change_percent), (None, None));
        assert!(bare.points.is_empty());

        let odd = quote(json!({
            "quote": {"price": "150", "change_24h_percent": "up"},
            "logo": "javascript:alert(1)",
            "points": [{"timestamp": 1, "price": {"units": "2"}}]
        }))
        .unwrap();
        assert_eq!(
            (odd.price, odd.change_percent, odd.logo),
            (None, None, None)
        );
        assert_eq!(odd.points, [2.0]);

        for nothing in [
            json!({}),
            json!(null),
            json!("x"),
            json!({"quote": {}, "points": []}),
        ] {
            assert_eq!(quote(nothing), None);
        }
    }

    struct Fixed(StockOutcome);

    #[async_trait]
    impl XApi for Fixed {
        async fn search(
            &self,
            _: &super::super::SearchRequest,
        ) -> anyhow::Result<super::super::SearchOutcome> {
            unreachable!()
        }
        async fn home(
            &self,
            _: &super::super::HomeRequest,
        ) -> anyhow::Result<super::super::SearchOutcome> {
            unreachable!()
        }
        async fn trends(
            &self,
            _: &super::super::TrendsRequest,
        ) -> anyhow::Result<super::super::TrendsOutcome> {
            unreachable!()
        }
        async fn states(
            &self,
            _: &super::super::StatesRequest,
        ) -> anyhow::Result<super::super::States> {
            unreachable!()
        }
        async fn translate(
            &self,
            _: &super::super::TranslateRequest,
        ) -> anyhow::Result<super::super::Translations> {
            unreachable!()
        }
        async fn stream(&self, _: &str) -> anyhow::Result<super::super::StreamOutcome> {
            unreachable!()
        }
        async fn stock(&self, symbol: &str) -> anyhow::Result<StockOutcome> {
            assert_eq!(symbol, "SPCX", "asked in capitals, and only for a symbol");
            Ok(self.0.clone())
        }
        async fn profile(&self, _: &str) -> anyhow::Result<super::super::ProfileOutcome> {
            unreachable!()
        }
        async fn post(&self, _: &str, _: bool) -> anyhow::Result<super::super::PostOutcome> {
            unreachable!()
        }
        async fn standing(
            &self,
            _: &[String],
        ) -> anyhow::Result<std::collections::HashMap<String, bool>> {
            unreachable!()
        }
        fn pacer(&self) -> &super::super::Pacer {
            unreachable!()
        }
    }

    #[tokio::test]
    async fn the_resolver_asks_x_only_about_symbols() {
        let quote = StockQuote {
            price: Some(150.35),
            ..StockQuote::default()
        };
        let stocks = XStocks::new(Arc::new(Fixed(StockOutcome::Quote(quote.clone()))));
        assert_eq!(stocks.quote("spcx").await.unwrap(), Quoted::Quote(quote));
        // Never asked: the fake would refuse them.
        assert_eq!(stocks.quote("../secrets").await.unwrap(), Quoted::Nothing);
        assert_eq!(stocks.quote("").await.unwrap(), Quoted::Nothing);

        let limited = StockOutcome::RateLimited { retry_after: None };
        let stocks = XStocks::new(Arc::new(Fixed(limited)));
        assert_eq!(
            stocks.quote("SPCX").await.unwrap(),
            Quoted::Busy { retry_after: None }
        );
        let stocks = XStocks::new(Arc::new(Fixed(StockOutcome::Missing)));
        assert_eq!(stocks.quote("SPCX").await.unwrap(), Quoted::Nothing);
    }
}
