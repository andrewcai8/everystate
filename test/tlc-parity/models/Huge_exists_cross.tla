---- MODULE Huge_exists_cross ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == ~\E t \in (1..1000) \X (1..1001) : FALSE
====
