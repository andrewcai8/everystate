---- MODULE SetEqEmptyProductsRegister ----
\* As SetEqEmptyProductsFailingFactor, with a filter that sets a register the invariant reads: it is never set.
EXTENDS Naturals, TLC
VARIABLE x
Init == TLCSet(1, 0) /\ x = 0
Next == x' = x
Inv == (({} \X {e \in SUBSET {1} : TLCSet(1, 7) /\ TRUE}) = ({} \X {1})) /\ TLCGet(1) = 0
====
