---- MODULE ViewLevelDistinct ----
\* As ViewLevelPrints: a VIEW that reads the level 1 as one value finds 0.4.1's distinct states.
EXTENDS Naturals, TLC
VARIABLE x
View == IF TLCGet("level") = 1 THEN 100 ELSE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
====
