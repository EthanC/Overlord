// Re-exports of the types generated from the Rust server by ts-rs
// (`cargo test export_bindings` in `server/`). Never edit `bindings/` by hand.

export type { ApiErrorBody } from './bindings/ApiErrorBody';
export type { ClientMessage } from './bindings/ClientMessage';
export type { CheckConfig } from './bindings/CheckConfig';
export type { ConfigBudget } from './bindings/ConfigBudget';
export type { ConfigCheck } from './bindings/ConfigCheck';
export type { ConfigField } from './bindings/ConfigField';
export type { CreateWidget } from './bindings/CreateWidget';
export type { Dashboard } from './bindings/Dashboard';
export type { DashboardDetail } from './bindings/DashboardDetail';
export type { DashboardTheme } from './bindings/DashboardTheme';
export type { Feed } from './bindings/Feed';
export type { FeedBadge } from './bindings/FeedBadge';
export type { FeedBadgeIcon } from './bindings/FeedBadgeIcon';
export type { FeedBadgeTone } from './bindings/FeedBadgeTone';
export type { FeedBlock } from './bindings/FeedBlock';
export type { FeedImage } from './bindings/FeedImage';
export type { FeedItem } from './bindings/FeedItem';
export type { FeedItemsPage } from './bindings/FeedItemsPage';
export type { FeedItemsQuery } from './bindings/FeedItemsQuery';
export type { FeedLinkPreview } from './bindings/FeedLinkPreview';
export type { FeedList } from './bindings/FeedList';
export type { FeedAnimation } from './bindings/FeedAnimation';
export type { FeedIcon } from './bindings/FeedIcon';
export type { FeedListItem } from './bindings/FeedListItem';
export type { FeedMedia } from './bindings/FeedMedia';
export type { FeedDisclosure } from './bindings/FeedDisclosure';
export type { FeedDisclosureKind } from './bindings/FeedDisclosureKind';
export type { FeedNote } from './bindings/FeedNote';
export type { FeedNoteTone } from './bindings/FeedNoteTone';
export type { FeedPoll } from './bindings/FeedPoll';
export type { FeedPollOption } from './bindings/FeedPollOption';
export type { FeedPost } from './bindings/FeedPost';
export type { FeedProfile } from './bindings/FeedProfile';
export type { FeedQuote } from './bindings/FeedQuote';
export type { FeedQuoteKind } from './bindings/FeedQuoteKind';
export type { FeedQuoteUnavailable } from './bindings/FeedQuoteUnavailable';
export type { FeedReply } from './bindings/FeedReply';
export type { FeedRepost } from './bindings/FeedRepost';
export type { FeedSpan } from './bindings/FeedSpan';
export type { FeedSpec } from './bindings/FeedSpec';
export type { FeedState } from './bindings/FeedState';
export type { FeedStatus } from './bindings/FeedStatus';
export type { FeedStock } from './bindings/FeedStock';
export type { FeedText } from './bindings/FeedText';
export type { FeedTranslation } from './bindings/FeedTranslation';
export type { FeedUser } from './bindings/FeedUser';
export type { FeedVideo } from './bindings/FeedVideo';
export type { FieldInput } from './bindings/FieldInput';
export type { GridLayout } from './bindings/GridLayout';
export type { LayoutItem } from './bindings/LayoutItem';
export type { LayoutUpdate } from './bindings/LayoutUpdate';
export type { ListAction } from './bindings/ListAction';
export type { ListAvatar } from './bindings/ListAvatar';
export type { ListImage } from './bindings/ListImage';
export type { ListItem } from './bindings/ListItem';
export type { ListMedia } from './bindings/ListMedia';
export type { SelectOption } from './bindings/SelectOption';
export type { ServerMessage } from './bindings/ServerMessage';
import type { ServerMessage } from './bindings/ServerMessage';
export type { SourceMeta } from './bindings/SourceMeta';
export type { SourceOutput } from './bindings/SourceOutput';
export type { StockQuote } from './bindings/StockQuote';
export type { TermsJoin } from './bindings/TermsJoin';
export type { UpdateDashboard } from './bindings/UpdateDashboard';
export type { UpdateWidget } from './bindings/UpdateWidget';
export type { Widget } from './bindings/Widget';
export type { WidgetMargin } from './bindings/WidgetMargin';
export type { WidgetRadius } from './bindings/WidgetRadius';
export type { JsonValue } from './bindings/serde_json/JsonValue';

/** Server messages that concern one dashboard. */
export type DashboardMessage = Extract<
	ServerMessage,
	{ type: 'dashboard_subscribed' } | { type: 'dashboard_changed' }
>;

/** Server messages that concern one feed. */
export type FeedMessage =
	| Exclude<ServerMessage, { type: 'hello' } | { type: 'error' } | DashboardMessage>
	| { type: 'error'; message: string; feed_id: string };
