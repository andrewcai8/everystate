---- MODULE EmptyFactorFailingFilterInDomain ----
\* As EmptyFactorFailingFilterInProduct, the product as the domain of a set of functions: TLC enumerates the
\* domain first, prints once and fails.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME [{a \in SUBSET {1} : PrintT("SKIP") /\ 1 = "boom"} \X {} -> {1}] = {<<>>}
====
