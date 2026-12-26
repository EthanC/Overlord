-- The X sources linked an X Article to `x.com/<handle>/article/<article id>`,
-- which X does not find: that path takes the id of the post that publishes the
-- article. They now link it to that post (`article` in
-- `server/src/sources/x/post.rs`). A post stored before keeps the dead link
-- until X sends it again, which it does only for recent ones, so the links are
-- rewritten here:
--
--   * an article the stored post published itself gets the post's link. It is
--     the author's own, and came out as the post did (within the hour; a post's
--     id holds the milliseconds since X's epoch above its low 22 bits), where
--     one the author quotes later did not;
--   * of any other (a quoted post's), the payload does not name the post, so it
--     gets the link X itself puts in a post for an article, by the article's id.
UPDATE feed_items AS item
SET payload = jsonb_set(item.payload, '{quote,url}', to_jsonb(
        CASE
            WHEN item.payload ->> 'url' ~ '^https://x\.com/[^/]+/status/[0-9]+$'
                AND lower(split_part(item.payload ->> 'url', '/', 4))
                    = lower(split_part(item.payload -> 'quote' ->> 'url', '/', 4))
                AND abs(
                    extract(epoch FROM (item.payload -> 'quote' ->> 'published_at')::timestamptz)
                    - (div(split_part(item.payload ->> 'url', '/', 6)::numeric, 4194304)
                        + 1288834974657) / 1000
                ) < 3600
            THEN item.payload ->> 'url'
            ELSE 'https://x.com/i/article/' || split_part(item.payload -> 'quote' ->> 'url', '/', 6)
        END
    ))
FROM feeds
WHERE feeds.id = item.feed_id
  AND feeds.source IN ('x_search', 'x_home')
  AND item.payload -> 'quote' ->> 'url' ~ '^https://x\.com/[^/]+/article/[0-9]+$';

-- An article quoted by a quoted post.
UPDATE feed_items AS item
SET payload = jsonb_set(item.payload, '{quote,quote,url}', to_jsonb(
        'https://x.com/i/article/' || split_part(item.payload -> 'quote' -> 'quote' ->> 'url', '/', 6)
    ))
FROM feeds
WHERE feeds.id = item.feed_id
  AND feeds.source IN ('x_search', 'x_home')
  AND item.payload -> 'quote' -> 'quote' ->> 'url' ~ '^https://x\.com/[^/]+/article/[0-9]+$';
