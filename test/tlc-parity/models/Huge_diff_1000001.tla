---- MODULE Huge_diff_1000001 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..1000002) \ {1}
Next == UNCHANGED x
====
