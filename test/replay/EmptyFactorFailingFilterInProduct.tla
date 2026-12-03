---- MODULE EmptyFactorFailingFilterInProduct ----
\* As EmptyFactorNatInProduct, a filter that prints and fails before the empty factor: TLC prints once and
\* fails. ff01563 answered without evaluating it.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME (({a \in SUBSET {1} : PrintT("SKIP") /\ 1 = "boom"} \X {}) \X {1}) = {}
====
