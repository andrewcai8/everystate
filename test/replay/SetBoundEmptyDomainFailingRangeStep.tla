---- MODULE SetBoundEmptyDomainFailingRangeStep ----
\* A step compares [{} -> F] with {<<>>}, F a filter that fails: TLC 1.7.4 never evaluates F (as
\* SetBoundEmptyDomainFailingRangeHeld), and the step is taken.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = 0 /\ ([{} -> {y \in SUBSET {1} : 1 = "a"}] = {<<>>})
====
