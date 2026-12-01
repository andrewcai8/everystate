---- MODULE IntervalSizeInvariant ----
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = IF Cardinality(0..2147483647) > 2147483647 THEN 1 ELSE 0
Inv == x = 0
====