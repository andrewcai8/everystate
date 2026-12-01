---- MODULE Huge_card_fcn30 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality([1..30 -> BOOLEAN]) > 0
====
