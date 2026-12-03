---- MODULE Huge_fcnset_eq_empty ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == [1..20 -> BOOLEAN] # {}
====
