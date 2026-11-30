---- MODULE PrefetchWorkerLevel ----
\* With workers, the successor of x = 0 is fingerprinted at its own level, 2, where its filter keeps both
\* subsets and it is the initial state x = 1 again; at the level of x = 0 it would be a new state that
\* violates Inv. One worker fingerprints it at the level of x = 0 and finds that violation, as 0.4.1's
\* one worker does; 0.4.1's workers find none (.3w.out, and .3w-mb0-noarch.out, the same: with no
\* violation there is no behaviour for a new search to print).
EXTENDS Naturals, TLC
VARIABLES x, y
Init == \/ (x = 0 /\ y = {})
        \/ (x = 1 /\ y = {{}, {1}})
        \/ (x \in 2..20 /\ y = {})
Next == \/ (x = 0 /\ x' = 1 /\ y' = {a \in SUBSET {1} : TLCGet("level") = 2})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == x = 1 => y = {{}, {1}}
====
