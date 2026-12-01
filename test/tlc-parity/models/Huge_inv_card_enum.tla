---- MODULE Huge_inv_card_enum ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality({i : i \in 1..1000001}) > 0
====
