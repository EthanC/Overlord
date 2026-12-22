//! `x_search`: the results of a search on X, polled.

use std::sync::Arc;

use async_trait::async_trait;
use serde::Deserialize;

use serde_json::Value;

use super::{
    Product, Queue, SearchRequest, XApi,
    query::{self, QueryConfig},
    timeline::{self, Order},
};
use crate::sources::{ConfigBudget, ConfigField, FeedContext, Source, SourceMeta, SourceOutput};

pub struct XSearchSource {
    api: Arc<dyn XApi>,
}

impl XSearchSource {
    pub fn new(api: Arc<dyn XApi>) -> Self {
        Self { api }
    }
}

#[derive(Deserialize)]
struct Config {
    /// The search, as the form's fields (see [`query`]).
    #[serde(flatten)]
    query: QueryConfig,
    sort: Product,
}

#[async_trait]
impl Source for XSearchSource {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "x_search".into(),
            name: "X Search".into(),
            description: "Posts on X that match a search.".into(),
            // How the results come first, then the search's sections.
            fields: {
                let mut fields = vec![
                    ConfigField::select("sort", "Results", &[("latest", "Latest"), ("top", "Top")])
                        .default("latest"),
                    timeline::interval_field(),
                ];
                fields.extend(query::fields());
                fields
            },
            output: SourceOutput::Feed,
        }
    }

    fn validate(&self, config: &Value) -> Result<(), String> {
        let config = QueryConfig::deserialize(config).map_err(|e| e.to_string())?;
        config.build().map(drop)
    }

    fn budget(&self, config: &Value) -> Option<ConfigBudget> {
        let text = QueryConfig::deserialize(config).ok()?.compose().ok()?;
        Some(ConfigBudget {
            label: "Query".into(),
            used: text.chars().count() as u32,
            limit: query::MAX_QUERY as u32,
            text,
            editable: true,
        })
    }

    fn match_terms(&self, config: &Value) -> Vec<String> {
        QueryConfig::deserialize(config)
            .map(|config| config.match_terms())
            .unwrap_or_default()
    }

    fn apply_text(&self, config: &Value, text: &str) -> Option<Value> {
        let mut config = config.as_object().cloned().unwrap_or_default();
        for field in query::fields() {
            config.remove(&field.key);
        }
        config.extend(query::parse(text));
        Some(Value::Object(config))
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let config: Config = ctx.config_as()?;
        let query = config.query.build().map_err(anyhow::Error::msg)?;
        let order = match config.sort {
            Product::Latest => Order::Newest,
            Product::Top => Order::Ranked,
        };
        timeline::poll(&ctx, order, self.api.pacer(), Queue::Search, |reach| {
            let request = SearchRequest {
                query: query.clone(),
                product: config.sort,
                max_pages: reach.max_pages,
                since_id: reach.since_id,
            };
            async move { self.api.search(&request).await }
        })
        .await
    }
}
