---- MODULE SetEqHugeRecordSetsUnequalNames ----
\* Two sets of 10^8 records with other field names: TLC 1.7.4 answers FALSE from the names.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ~([a : 1..10000, b : 1..10000] = [c : 1..10000, d : 1..10000])
====
