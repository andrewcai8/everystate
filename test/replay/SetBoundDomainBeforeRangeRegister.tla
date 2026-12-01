---- MODULE SetBoundDomainBeforeRangeRegister ----
\* As SetBoundDomainBeforeRange, with a register the domain sets and the range reads: the range sees it set, as in TLC
\* 1.7.4, and the invariant holds.
EXTENDS Naturals, TLC
ASSUME TLCSet(1, 0)
VARIABLE x
Init == x = 0
Next == x' = x
Inv == [{e \in SUBSET {1} : TLCSet(1, 1) /\ TRUE} -> {e \in SUBSET {1} : TLCGet(1) = 1}] # {}
====
