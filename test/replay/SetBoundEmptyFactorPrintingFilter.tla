---- MODULE SetBoundEmptyFactorPrintingFilter ----
\* As SetBoundEmptyFactorFailingFilter, with a filter that prints: nothing prints.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ({} \X {e \in SUBSET {1} : PrintT("AFTER_EMPTY") /\ TRUE}) = {}
====
