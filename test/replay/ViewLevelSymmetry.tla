---- MODULE ViewLevelSymmetry ----
\* As ViewLevelInvariant, with a SYMMETRY.
EXTENDS Naturals, TLC
CONSTANTS A, B
VARIABLE x
Perms == Permutations({A, B})
View == IF TLCGet("level") = 1 THEN 100 ELSE x
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == x # 2
====
