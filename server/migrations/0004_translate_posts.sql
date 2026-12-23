-- Whether a post that came with a translation shows it in place of its text at first.
ALTER TABLE dashboards ADD COLUMN translate_posts boolean NOT NULL DEFAULT true;
