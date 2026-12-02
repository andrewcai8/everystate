---- MODULE SetBoundNestedFactorHuge ----
\* A product whose first factor is a product of 49,999,000 tuples, built in a successor: TLC 1.7.4's enumerator walks
\* the factor without building it (`((Enumerable)sets[i]).elements()`) and fails at the 1,000,001st tuple of the
\* outer product, in under a second. c3a504a built the factor whole and ran out of memory.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == (x = 0 /\ x' = 1) \/ (x = 1 /\ x' = ((1..1000) \X (1..49999)) \X {1})
====
