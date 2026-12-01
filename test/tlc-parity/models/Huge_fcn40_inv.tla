---- MODULE Huge_fcn40_inv ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == [1..40 -> BOOLEAN] # {}
====
