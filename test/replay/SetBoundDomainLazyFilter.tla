---- MODULE SetBoundDomainLazyFilter ----
\* \E over [F -> {1}], F a filter of SUBSET (1..20) keeping its 1,048,576 sets: TLC 1.7.4's enumerator of a set of
\* functions builds the domain (`domain.toSetEnum()`) and fails; 0.4.1 answered.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
Inv == x = 0 \/ (\E f \in [{s \in SUBSET (1..20) : TRUE} -> {1}] : TRUE)
====
