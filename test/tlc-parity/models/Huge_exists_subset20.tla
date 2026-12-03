---- MODULE Huge_exists_subset20 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == ~\E s \in SUBSET (1..20) : FALSE
====
