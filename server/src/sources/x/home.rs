//! `x_home`: the home timeline of the account in `X_COOKIES`, polled.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use super::{
    HomeRequest, Queue, XApi,
    timeline::{self, Order},
};
use crate::sources::{ConfigField, FeedContext, Source, SourceMeta, SourceOutput};

/// The tab of X's home page to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeTimeline {
    /// Following, sorted by Recent: the posts of the accounts it follows,
    /// newest first.
    Following,
    /// Following, sorted by Popular: the same posts, ranked by X.
    Popular,
    /// For You: X's picks for the account.
    ForYou,
}

impl HomeTimeline {
    /// How the timeline's posts come: only Following comes newest first.
    fn order(self) -> Order {
        match self {
            Self::Following => Order::Newest,
            Self::Popular | Self::ForYou => Order::Ranked,
        }
    }

    /// The queue whose budget reading it draws on: Following is one
    /// operation of X's however it is sorted, For You another.
    pub(super) fn queue(self) -> Queue {
        match self {
            Self::Following | Self::Popular => Queue::HomeLatest,
            Self::ForYou => Queue::HomeForYou,
        }
    }
}

pub struct XHomeSource {
    api: Arc<dyn XApi>,
}

impl XHomeSource {
    pub fn new(api: Arc<dyn XApi>) -> Self {
        Self { api }
    }
}

#[derive(Deserialize)]
struct Config {
    timeline: HomeTimeline,
}

#[async_trait]
impl Source for XHomeSource {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "x_home".into(),
            name: "X Home".into(),
            description: "The home timeline of the X account: Following or For You.".into(),
            fields: vec![
                ConfigField::select(
                    "timeline",
                    "Timeline",
                    &[
                        ("following", "Following - Latest"),
                        ("popular", "Following - Popular"),
                        ("for_you", "For You"),
                    ],
                )
                .default("following"),
                timeline::interval_field(),
            ],
            output: SourceOutput::Feed,
        }
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let Config { timeline } = ctx.config_as()?;
        let (pacer, queue) = (self.api.pacer(), timeline.queue());
        timeline::poll(&ctx, timeline.order(), pacer, queue, |reach| {
            let request = HomeRequest {
                timeline,
                max_pages: reach.max_pages,
                since_id: reach.since_id,
            };
            async move { self.api.home(&request).await }
        })
        .await
    }
}
