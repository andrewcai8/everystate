---- MODULE Huge_fcn40_state ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = [1..40 -> BOOLEAN]
Next == UNCHANGED x
====
