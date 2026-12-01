---- MODULE Huge_card_filter ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality({i \in 1..1000001 : TRUE}) > 0
====
