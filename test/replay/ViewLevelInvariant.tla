---- MODULE ViewLevelInvariant ----
\* As ViewLevelDistinct, with an invariant violated at x = 2 (one worker missed it under 1a84482).
EXTENDS Naturals, TLC
VARIABLE x
View == IF TLCGet("level") = 1 THEN 100 ELSE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == x # 2
====
