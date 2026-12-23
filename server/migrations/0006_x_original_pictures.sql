-- The X sources now store every picture at its original size
-- (`server/src/sources/x/image.rs`), where they stored X's `medium` size (an
-- address without a `name`) and the 400 px avatar. Posts stored before keep the
-- addresses they were stored with until X sends them again, which it does only
-- for recent ones, so they are rewritten here the same way:
--
--   * a picture or a poster in a folder X keeps sizes of gets `name=orig`, in
--     place of any size it names;
--   * an avatar loses the `_400x400` before its extension: X has the original
--     under the name alone.
--
-- Only the values of `url`, `poster` and `avatar` are touched: an address in a
-- post's text stays as it was written. A video keeps the file it was stored
-- with, since the payload does not hold X's other files of it.
UPDATE feed_items AS item
SET payload = regexp_replace(
        regexp_replace(
            regexp_replace(
                item.payload::text,
                '("(?:url|poster)": "https://pbs\.twimg\.com/(?:media|ext_tw_video_thumb|amplify_video_thumb|tweet_video_thumb)/[^"?]+)"',
                '\1?name=orig"',
                'g'
            ),
            '("(?:url|poster)": "https://pbs\.twimg\.com/(?:media|ext_tw_video_thumb|amplify_video_thumb|tweet_video_thumb|card_img)/[^"?]+\?(?:[^"]*&)?name=)[^"&]+',
            '\1orig',
            'g'
        ),
        '("avatar": "https://(?:pbs\.twimg\.com/profile_images|abs\.twimg\.com/sticky/default_profile_images)/[^"]+)_400x400((?:\.[A-Za-z0-9]+)?")',
        '\1\2',
        'g'
    )::jsonb
FROM feeds
WHERE feeds.id = item.feed_id
  AND feeds.source IN ('x_search', 'x_home')
  AND item.payload::text ~ '"(url|poster|avatar)": "https://(pbs|abs)\.twimg\.com/';
