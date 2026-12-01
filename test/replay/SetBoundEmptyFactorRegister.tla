---- MODULE SetBoundEmptyFactorRegister ----
\* As SetBoundEmptyFactorFailingFilter, with a filter that sets a register the invariant reads: it is never set, and
\* the invariant holds.
EXTENDS Naturals, TLC
ASSUME TLCSet(1, 0)
VARIABLE x
Init == x = 0
Next == x' = x
Inv == (({} \X {e \in SUBSET {1} : TLCSet(1, 99) /\ TRUE}) = {}) /\ TLCGet(1) = 0
====
