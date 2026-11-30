---- MODULE PrefetchTLCSetFalsePass ----
\* Fingerprinting the second successor runs its filter, and with it TLCSet(1, 99): that follows the first
\* successor's invariant, which reads register 1 before it.
EXTENDS Naturals, TLC
ASSUME TLCSet(1, 0)
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {})
        \/ (x = 0 /\ x' = 2 /\ y' = {a \in SUBSET {1} : TLCSet(1, 99) /\ TRUE})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == x = 1 => TLCGet(1) = 99
====
