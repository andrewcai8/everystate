---- MODULE SetBoundCardinalityLazyFilter ----
\* Cardinality of a filter of SUBSET (1..20) keeping its 1,048,576 sets: TLC 1.7.4's size() of a filter builds it,
\* and fails at the 1,000,001st; 0.4.1 answered.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
Inv == x = 0 \/ (Cardinality({s \in SUBSET (1..20) : TRUE}) > 0)
====
