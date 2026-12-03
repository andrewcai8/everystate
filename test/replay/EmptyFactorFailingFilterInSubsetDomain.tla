---- MODULE EmptyFactorFailingFilterInSubsetDomain ----
\* As EmptyFactorFailingFilterInProduct, the filter under SUBSET as the domain of a set of functions into the
\* empty set: TLC builds the domain, prints once and fails.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME ([SUBSET {a \in SUBSET {1} : PrintT("SKIP") /\ 1 = "boom"} -> {}] \X {1}) = {}
====
