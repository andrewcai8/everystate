---- MODULE Huge_tostring_subset20 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == ToString(SUBSET (1..20)) # ""
====
