---- MODULE SetBoundEmptyFieldRegister ----
\* A set of records with an empty field before a filter that sets a register, compared with {}: TLC 1.7.4 takes
\* each field's first element in turn and stops at the empty one; the register is never set.
EXTENDS Naturals, TLC
ASSUME TLCSet(1, 0)
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ([a : {}, b : {e \in SUBSET {1} : TLCSet(1, 99) /\ TRUE}] = {}) /\ TLCGet(1) = 0
====
