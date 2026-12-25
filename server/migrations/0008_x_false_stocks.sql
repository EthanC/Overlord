-- X takes some words spelled with a `$` for cashtags (the band "$uicideboy$"),
-- and the X sources made a stock card of them. They no longer do
-- (`is_ticker` in `server/src/sources/x/stock.rs`), but a post stored before
-- keeps its card until X sends it again, which it does only for recent ones.
-- So the cards of symbols too long for a ticker (over 6 characters before a
-- `.` or `_`) that X gave no name for are taken off here.
UPDATE feed_items AS item
SET payload = item.payload - 'stock'
FROM feeds
WHERE feeds.id = item.feed_id
  AND feeds.source IN ('x_search', 'x_home')
  AND item.payload -> 'stock' ->> 'name' IS NULL
  AND item.payload -> 'stock' ->> 'symbol' ~ '^[^._]{7,}';
