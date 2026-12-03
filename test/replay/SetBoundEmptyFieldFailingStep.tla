---- MODULE SetBoundEmptyFieldFailingStep ----
\* A step compares [zz : {}, s : F] with {}, F a filter that fails: the empty field ends the enumeration, and the
\* step is taken.
EXTENDS Naturals, Sequences
VARIABLE v
Init == v = 0
Next == v' = 0 /\ ([zz : {}, s : {y \in SUBSET {1} : 1 = "a"}] = {})
====
