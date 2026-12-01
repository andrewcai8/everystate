---- MODULE PrintCountOverflowSubset ----
\* As PrintCountOverflow: SUBSET (1..31) inside a product with an empty factor.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString((SUBSET (1..31)) \X {})>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
