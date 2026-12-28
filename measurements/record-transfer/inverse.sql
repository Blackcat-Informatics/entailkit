-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
-- SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

-- The only data parameters are the public view, mapping and audit.
WITH RECURSIVE
  digit(n) AS (VALUES(0) UNION ALL SELECT n+1 FROM digit WHERE n<7),
  candidate(x,y) AS (VALUES(:x,:y),(:x+1,:y)),
  pair AS (
    SELECT x, y, n AS a, 0 AS b, 1 AS width
    FROM candidate CROSS JOIN digit
    WHERE :domain='pair' AND n<3
  ),
  pressure AS (
    SELECT x, y, ord.n AS a, dev.n AS b, 4 AS width
    FROM candidate CROSS JOIN digit AS ord CROSS JOIN digit AS dev
    WHERE :domain='pressure' AND ord.n<2 AND dev.n<4
      AND (dev.n>=2 OR dev.n=ord.n)
  ),
  population AS (
    SELECT x, y, ranks.n AS a, years.n AS b, 8 AS width
    FROM candidate CROSS JOIN digit AS ranks CROSS JOIN digit AS years
    WHERE :domain='population' AND ranks.n<3
  ),
  universe AS (
    SELECT * FROM pair UNION ALL SELECT * FROM pressure UNION ALL SELECT * FROM population
  )
SELECT a * width + b FROM universe
WHERE x=:x AND y=:y AND CASE
    WHEN :condition=0 THEN TRUE
    WHEN :condition=3 AND :domain='pressure' THEN b=3
    ELSE a=:condition-1
END
ORDER BY 1;
