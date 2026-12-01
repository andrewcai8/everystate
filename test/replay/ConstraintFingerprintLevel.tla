---- MODULE ConstraintFingerprintLevel ----
\* With a CONSTRAINT, a successor is fingerprinted at the level of the state expanded, as without one and as
\* TLC does, so a set filter reading the level gives TLC's value (it was fingerprinted one level later).
EXTENDS Naturals, TLC
VARIABLES x, y
Init == x \in 0..5 /\ y = {}
Next == \/ (x = 0 /\ x' = 10 /\ y' = {a \in SUBSET {1} : TLCGet("level") = 1})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
C == TRUE
Inv == x = 10 => y = {{}, {1}}
====
