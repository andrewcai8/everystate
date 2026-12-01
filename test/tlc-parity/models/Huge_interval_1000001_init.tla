---- MODULE Huge_interval_1000001_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 1..1000001
Next == UNCHANGED x
====
