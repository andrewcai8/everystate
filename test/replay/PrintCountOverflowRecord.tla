---- MODULE PrintCountOverflowRecord ----
\* As PrintCountOverflow: SUBSET (1..40) as the set of a record field.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString([a : SUBSET (1..40)])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
