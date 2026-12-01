---- MODULE Huge_card_cross ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality((1..1000) \X (1..1001)) > 0
====
