---- MODULE SetBoundDomainFailsRangeUnseen ----
\* A set of functions whose domain fails and whose range prints: TLC 1.7.4 fails building the domain and never
\* evaluates the range, so nothing prints.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
Inv == x = 0 \/ ([{e \in SUBSET {1} : 1 = "dom_boom"} -> {e \in SUBSET {1} : PrintT("RNG_AFTER_BOOM") /\ TRUE}] = {})
====
