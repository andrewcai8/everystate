---- MODULE Huge_diff_1000000 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..1000001) \ {1}
Next == UNCHANGED x
====
