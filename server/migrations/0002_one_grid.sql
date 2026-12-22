-- One grid for every dashboard, in place of the three grid sizes.
--
-- A dashboard had a grid of 24, 36 or 48 columns and as many rows, stretched over the
-- screen. The grid now has 24 rows on every screen and no width of its own: the web app
-- shows as many columns as fit the screen (12 for each default widget that fits: 48 on a
-- 1080p screen, 60 on a 1440p one, 96 on a 2160p one), and a layout is in those cells,
-- counted from the left.
--
-- Each widget keeps its area as it was on the screen its dashboard's size suited: small
-- (1080p) becomes 48 columns, medium (1440p) 60 and large (2160p) 96, all 24 rows. Every
-- edge moves to the nearest line of the new grid (halves round up), so widgets that touch
-- keep touching and widgets apart stay apart; a span that would vanish keeps one cell. A
-- widget left smaller than its type's minimum size is grown by the web app when it loads
-- the dashboard.
WITH grids (grid_size, old_columns, new_columns, old_rows, new_rows) AS (
    VALUES ('small', 24, 48, 24, 24),
           ('medium', 36, 60, 36, 24),
           ('large', 48, 96, 48, 24)
),
edges AS (
    SELECT w.id, g.new_columns, g.new_rows,
           (2 * w.x * g.new_columns + g.old_columns) / (2 * g.old_columns) AS x0,
           (2 * (w.x + w.w) * g.new_columns + g.old_columns) / (2 * g.old_columns) AS x1,
           (2 * w.y * g.new_rows + g.old_rows) / (2 * g.old_rows) AS y0,
           (2 * (w.y + w.h) * g.new_rows + g.old_rows) / (2 * g.old_rows) AS y1
    FROM widgets w
    JOIN dashboards d ON d.id = w.dashboard_id
    JOIN grids g ON g.grid_size = d.grid_size
),
spans AS (
    -- A layout the old grid did not hold (none should exist) still ends inside the new one.
    SELECT id, new_columns, new_rows, x0, y0,
           LEAST(GREATEST(x1 - x0, 1), new_columns) AS w,
           LEAST(GREATEST(y1 - y0, 1), new_rows) AS h
    FROM edges
)
UPDATE widgets
SET x = LEAST(s.x0, s.new_columns - s.w),
    y = LEAST(s.y0, s.new_rows - s.h),
    w = s.w,
    h = s.h
FROM spans s
WHERE widgets.id = s.id;

ALTER TABLE dashboards DROP COLUMN grid_size;
