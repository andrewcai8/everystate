---- MODULE Huge_inv_card_subset20 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality(SUBSET (1..20)) > 0
====
