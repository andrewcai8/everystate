---- MODULE ViewLevelActionProperty ----
\* As ViewLevelInvariant, an action property violated by the step to x = 2.
EXTENDS Naturals, TLC
VARIABLE x
View == IF TLCGet("level") = 1 THEN 100 ELSE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
P == [][x' # 2]_x
====
