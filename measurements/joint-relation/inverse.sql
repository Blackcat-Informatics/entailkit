-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
-- SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

-- Join the requested view to the files that can emit it. Keep the
-- mechanism and its file together when extending to other coordinates.
WITH RECURSIVE
    masks(h) AS (VALUES(0) UNION ALL SELECT h+1 FROM masks WHERE h<31),
    readings(r) AS (VALUES(0),(1)),
    permits(h,price) AS (
        SELECT h,2*(h&1)+((h>>1)&1)+((h>>2)&1)+3*((h>>3)&1)+((h>>4)&1)
        FROM masks
        WHERE (h&9) <> 9 AND (h&6) <> 2
          AND ((h&9) <> 0 OR (h&6) = 6)
    ),
    preimages(s,h,r,signs,price) AS (
        SELECT s,h,r,1+2*adverse,price
        FROM sources CROSS JOIN permits CROSS JOIN readings
        WHERE (direct OR (linked AND (r=0 OR (h&16)<>0)))
          AND NOT (:clear AND adverse)
    )
SELECT m,s,h,r,signs,price
FROM mechanisms JOIN preimages USING(s)
ORDER BY m,s,h,r;
