---- MODULE FingerprintErrorLevel ----
\* A successor whose set filter fails when fingerprinted at the level of the state expanded (where TLC
\* fingerprints it) and passes one level later: the error is reported, not passed over by fingerprinting it
\* again at the next level.
EXTENDS Naturals, TLC
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {a \in SUBSET {1} : TLCGet("level") = 1 => 1 = "boom"})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====
