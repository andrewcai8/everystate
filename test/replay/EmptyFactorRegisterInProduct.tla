---- MODULE EmptyFactorRegisterInProduct ----
\* As EmptyFactorFailingFilterInProduct, a filter that sets a register before the empty factor: TLC evaluates
\* it, so the step reads 42 and the invariant is violated. ff01563 skipped it and passed.
EXTENDS Naturals, TLC
VARIABLE x
ASSUME TLCSet(1, 0)
Init == x = 0 /\ (({a \in SUBSET {1} : TLCSet(1, 42) /\ TRUE} \X {}) \X {1}) = {}
Next == x = 0 /\ x' = TLCGet(1)
Inv == x # 42
====
