---- MODULE EmptyFactorFailingFilterInRange ----
\* As EmptyFactorFailingFilterInProduct, the product as the range of a set of functions on {1}: TLC takes the
\* range's first element, prints once and fails.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME [{1} -> ({a \in SUBSET {1} : PrintT("SKIP") /\ 1 = "boom"} \X {})] = {}
====
