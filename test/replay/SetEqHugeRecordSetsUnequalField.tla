---- MODULE SetEqHugeRecordSetsUnequalField ----
\* As SetEqHugeProductsUnequalFactor, for two sets of 10^8 records that differ in a field's set.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ~([a : 1..10000, b : 1..10000] = [a : 1..10000, b : 1..10001])
====
