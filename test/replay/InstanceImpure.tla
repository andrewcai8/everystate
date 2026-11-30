---- MODULE InstanceImpure ----
\* TLCSet, TLCGet and RandomElement reached only through a module instance.
EXTENDS Naturals, TLC
VARIABLE x, r
H == INSTANCE HelperMod
Init == TLCSet(1, 0) /\ x = 0 /\ r = 0
DoStep == H!Bump(1) /\ x' = x + 1 /\ r' = H!Pick(1..100) + TLCGet(1)
Next == x < 6 /\ DoStep
Inv == x < 5
====
