---- MODULE ViewLevelFilterInvariant ----
\* As ViewLevelInvariant, the level read by a set filter in the VIEW.
EXTENDS Naturals, TLC
VARIABLE x
View == IF {a \in SUBSET {1} : TLCGet("level") = 1} = {} THEN 100 ELSE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == x # 2
====
