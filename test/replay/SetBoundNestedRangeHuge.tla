---- MODULE SetBoundNestedRangeHuge ----
\* A set of functions whose range is a product of 1,001,000 tuples, built in a successor: TLC 1.7.4's enumerator
\* walks the range (`((Enumerable)range).elements()`), so the set has at least 1,001,000 functions and it fails at
\* the 1,000,001st, without building the range first.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == (x = 0 /\ x' = 1) \/ (x = 1 /\ x' = [{1} -> (1..1000) \X (1..1001)])
====
