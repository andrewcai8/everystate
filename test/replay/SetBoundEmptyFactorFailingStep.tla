---- MODULE SetBoundEmptyFactorFailingStep ----
\* A step compares {} \X F with {}, F a filter that fails: the empty factor ends the enumeration, and the step is
\* taken.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = 0 /\ (({} \X {y \in SUBSET {1} : 1 = "a"}) = {})
====
