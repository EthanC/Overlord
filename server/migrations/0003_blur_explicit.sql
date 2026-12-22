-- Whether media a source marks as explicit shows blurred until it is clicked.
ALTER TABLE dashboards ADD COLUMN blur_explicit boolean NOT NULL DEFAULT true;
