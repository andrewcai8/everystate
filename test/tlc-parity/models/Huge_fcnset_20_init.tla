---- MODULE Huge_fcnset_20_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = [1..20 -> BOOLEAN]
Next == UNCHANGED x
====
