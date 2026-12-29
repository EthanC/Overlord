-- The GitHub source has a new switch, `follows`, on by default. A stored
-- config gets it as normalizing it again would give it (`fields` in
-- `server/src/sources/github/activity.rs`). All gain the same, so no two feeds
-- become equal; `config_hash` is generated from `config`.
UPDATE feeds
SET config = config || '{"follows": true}'
WHERE source = 'github_activity' AND NOT config ? 'follows';
