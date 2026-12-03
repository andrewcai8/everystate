---- MODULE SetBoundEmptyDomainFailingRangeHeld ----
\* [{} -> F] held in a state, F a filter that fails: TLC 1.7.4 builds the domain, finds it empty and never
\* evaluates F, so the state is {<<>>}.
EXTENDS Naturals
VARIABLE x
Init == x = [{} -> {e \in SUBSET {1} : 1 = "boom"}]
Next == x' = x
====
