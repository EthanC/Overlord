//! [`DashboardWrite`]: a change to a dashboard or its widgets, and what must
//! follow it.

use serde_json::Value;
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::extract::ClientId;
use crate::{
    auth::CurrentUser,
    db,
    error::{AppError, AppResult},
    models::Feed,
    state::AppState,
};

/// One transaction that changes a dashboard or its widgets, together with what
/// its commit owes the rest of the server: the tasks of the feeds its widgets
/// took are started, the feeds it left without a widget are deleted and their
/// tasks stopped, and the dashboard's other tabs are told to reload
/// (`Hub::dashboard_changed`).
///
/// Every handler that changes a dashboard or a widget makes the change
/// through one: its statements on [`conn`](Self::conn), the feeds its widgets
/// take and give up through [`feed`](Self::feed),
/// [`feed_for_widget`](Self::feed_for_widget) and
/// [`release`](Self::release), and [`commit`](Self::commit) at the end.
/// Dropped without a commit (an error on the way), it changes nothing and
/// tells nobody.
pub(super) struct DashboardWrite<'a> {
    state: &'a AppState,
    user: CurrentUser,
    /// The client making the change, which need not be told of it.
    client: Option<String>,
    tx: Transaction<'static, Postgres>,
    /// Feeds whose tasks must run once the change is committed.
    taken: Vec<Feed>,
    /// Feeds the change deleted, whose tasks must stop once it is committed.
    orphaned: Vec<Uuid>,
}

impl<'a> DashboardWrite<'a> {
    pub async fn begin(
        state: &'a AppState,
        user: CurrentUser,
        ClientId(client): ClientId,
    ) -> AppResult<Self> {
        Ok(Self {
            state,
            user,
            client,
            tx: state.db.begin().await?,
            taken: Vec::new(),
            orphaned: Vec::new(),
        })
    }

    /// The transaction's connection, for the change's own statements.
    pub fn conn(&mut self) -> &mut PgConnection {
        &mut self.tx
    }

    /// The id of the user's feed for `source` and its normalized `config`,
    /// for a widget of this change: the shared one, or a new one for a source
    /// whose widgets each get their own.
    pub async fn feed(&mut self, source: &str, config: &Value) -> AppResult<Uuid> {
        let shared = self.state.sources.is_shared(source);
        let feed =
            db::feeds::find_or_create(&mut *self.tx, self.user.id, source, config, shared).await?;
        let id = feed.id;
        self.taken.push(feed);
        Ok(id)
    }

    /// Like [`feed`](Self::feed), for a widget there already is: the feed it
    /// has, when that has `source` and `config`. Resending a widget's source
    /// and config keeps its feed, which matters for sources that give every
    /// widget its own. Locks the widget for the rest of the change; fails
    /// with "not found" when the user has no such widget.
    pub async fn feed_for_widget(
        &mut self,
        widget_id: Uuid,
        source: &str,
        config: &Value,
    ) -> AppResult<Uuid> {
        let current =
            db::widgets::lock_matching_feed(&mut *self.tx, self.user.id, widget_id, source, config)
                .await?
                .ok_or_else(|| AppError::not_found("Widget"))?;
        match current {
            Some(id) => {
                self.taken.push(Feed {
                    id,
                    source: source.to_owned(),
                    config: config.clone(),
                    match_terms: Vec::new(),
                });
                Ok(id)
            }
            None => self.feed(source, config).await,
        }
    }

    /// A widget of this change gave up the feed `feed_id`: deletes it, with
    /// its items, if no widget references it any more.
    pub async fn release(&mut self, feed_id: Uuid) -> AppResult<()> {
        if db::feeds::delete_if_orphaned(&mut self.tx, feed_id).await? {
            self.orphaned.push(feed_id);
        }
        Ok(())
    }

    /// Commits the change to `dashboard_id` (or its widgets), then starts and
    /// stops the feeds' tasks and tells the dashboard's subscribers.
    pub async fn commit(self, dashboard_id: Uuid) -> AppResult<()> {
        self.tx.commit().await?;
        for feed in &self.taken {
            self.state.supervisor.ensure(feed);
        }
        for feed_id in self.orphaned {
            self.state.supervisor.stop(feed_id);
        }
        self.state.hub.dashboard_changed(dashboard_id, self.client);
        Ok(())
    }

    /// Ends a change that turned out to change nothing: nobody is told.
    pub async fn cancel(self) -> AppResult<()> {
        Ok(self.tx.rollback().await?)
    }
}
