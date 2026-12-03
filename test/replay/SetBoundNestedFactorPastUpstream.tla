---- MODULE SetBoundNestedFactorPastUpstream ----
\* A product whose first factor is a product of 100,000,000 tuples, built in a successor: TLC 1.7.4 fails at the
\* 1,000,001st tuple of the outer product, with no behaviour (the exception of computing a state). c3a504a met
\* upstream's bound of 50,000,000 on building the factor and printed the behaviour.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == (x = 0 /\ x' = 1) \/ (x = 1 /\ x' = ((1..10000) \X (1..10000)) \X {1})
====
