-- A `terms` field of a source's config (a list of terms, edited as chips) now
-- holds each term once: normalization drops a term that repeats an earlier one
-- of its field (`unique_terms` in `server/src/sources/schema.rs`). Searches
-- stored before may hold one twice, so they are rewritten here by the same
-- rule, which `pg_temp.unique_terms` below spells out again; change both
-- together. Only `x_search` has such fields:
--
--   * "All of these words", whose terms all count;
--   * "Any of these words", the hashtags and the three lists of accounts, whose
--     terms are alternatives: a leading `-` or `+` means nothing there, and the
--     hashtags and accounts are the same with or without their `#` or `@`.
--
-- Terms are compared without regard to case, as `lower()` folds it here: the
-- same as the server for ASCII, and for other letters as far as the database's
-- locale knows them.
--
-- Two feeds that become the same search are one feed: the oldest keeps its
-- posts and its state, the widgets of the others move to it, and the others
-- go, with their posts.

-- `value` without the terms that repeat an earlier one, the rest as written
-- with a space between them; `value` itself when none repeats.
CREATE FUNCTION pg_temp.unique_terms(value text, any_join boolean, prefix text)
RETURNS text
LANGUAGE plpgsql
AS $$
DECLARE
    -- What Rust's `char::is_whitespace` takes for white space.
    spaces constant text := (
        SELECT string_agg(chr(code), '')
        FROM unnest(
            ARRAY[9, 10, 11, 12, 13, 32, 133, 160, 5760, 8232, 8233, 8239, 8287, 12288]
            || ARRAY(SELECT generate_series(8192, 8202))
        ) AS code
    );
    terms text[] := '{}';
    kept text[] := '{}';
    seen text[] := '{}';
    current text := '';
    depth integer := 0;
    quoted boolean := false;
    c text;
    term text;
    key text;
BEGIN
    IF value IS NULL THEN
        RETURN NULL;
    END IF;

    -- The terms: split at the spaces and commas outside double quotes and
    -- brackets. Curly quotes count as straight ones, and a quote left open is
    -- closed.
    FOREACH c IN ARRAY string_to_array(value, NULL) LOOP
        IF c IN ('"', '“', '”') THEN
            quoted := NOT quoted;
            current := current || '"';
        ELSIF c = '(' AND NOT quoted THEN
            depth := depth + 1;
            current := current || c;
        ELSIF c = ')' AND NOT quoted THEN
            depth := greatest(depth - 1, 0);
            current := current || c;
        ELSIF NOT quoted AND depth = 0 AND (c = ',' OR strpos(spaces, c) > 0) THEN
            IF current <> '' THEN
                terms := array_append(terms, current);
                current := '';
            END IF;
        ELSE
            current := current || c;
        END IF;
    END LOOP;
    IF quoted THEN
        current := current || '"';
    END IF;
    IF current <> '' THEN
        terms := array_append(terms, current);
    END IF;

    -- `OR` binds the terms beside it where all terms count: the `a` after
    -- `a OR b` repeats nothing, so such a value is left alone.
    IF NOT any_join AND 'OR' = ANY (terms) THEN
        RETURN value;
    END IF;

    FOREACH term IN ARRAY terms LOOP
        -- What makes two terms the same term; null for what is no term.
        key := term;
        IF any_join THEN
            key := ltrim(key, '-+');
            IF key IN ('', 'OR', '""') THEN
                key := NULL;
            END IF;
        ELSIF key = 'AND' THEN
            key := NULL;
        END IF;
        IF key IS NOT NULL THEN
            IF prefix IS NOT NULL AND left(key, length(prefix)) <> prefix THEN
                key := prefix || key;
            END IF;
            key := lower(key);
            IF key = ANY (seen) THEN
                CONTINUE;
            END IF;
            seen := array_append(seen, key);
        END IF;
        kept := array_append(kept, term);
    END LOOP;

    IF cardinality(kept) = cardinality(terms) THEN
        RETURN value;
    END IF;
    RETURN array_to_string(kept, ' ');
END
$$;

-- An `x_search` config with each of its lists of terms made unique.
CREATE FUNCTION pg_temp.unique_search_terms(config jsonb)
RETURNS jsonb
LANGUAGE plpgsql
AS $$
DECLARE
    field record;
BEGIN
    FOR field IN
        SELECT *
        FROM (VALUES
            ('all_words', false, NULL),
            ('any_words', true, NULL),
            ('hashtags', true, '#'),
            ('from_accounts', true, '@'),
            ('to_accounts', true, '@'),
            ('mentioning', true, '@')
        ) AS fields (key, any_join, prefix)
    LOOP
        IF jsonb_typeof(config -> field.key) = 'string' THEN
            config := jsonb_set(
                config,
                ARRAY[field.key],
                to_jsonb(pg_temp.unique_terms(config ->> field.key, field.any_join, field.prefix))
            );
        END IF;
    END LOOP;
    RETURN config;
END
$$;

-- Every stored search as it is to be, and the feed that stands for it: itself,
-- or the oldest of the shared feeds that become the same search.
CREATE TEMP TABLE unique_terms_feeds ON COMMIT DROP AS
SELECT
    id,
    config,
    CASE
        WHEN shared THEN
            first_value(id) OVER (PARTITION BY user_id, shared, config ORDER BY created_at, id)
        ELSE id
    END AS keeper
FROM (
    SELECT id, user_id, shared, created_at, pg_temp.unique_search_terms(config) AS config
    FROM feeds
    WHERE source = 'x_search'
) AS searches;

UPDATE widgets
SET feed_id = search.keeper
FROM unique_terms_feeds AS search
WHERE widgets.feed_id = search.id
  AND search.keeper <> search.id;

DELETE FROM feeds
USING unique_terms_feeds AS search
WHERE feeds.id = search.id
  AND search.keeper <> search.id;

UPDATE feeds
SET config = search.config
FROM unique_terms_feeds AS search
WHERE feeds.id = search.id
  AND feeds.config <> search.config;

DROP FUNCTION pg_temp.unique_search_terms(jsonb);
DROP FUNCTION pg_temp.unique_terms(text, boolean, text);
