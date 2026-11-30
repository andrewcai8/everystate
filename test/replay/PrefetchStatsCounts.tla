---- MODULE PrefetchStatsCounts ----
\* Each successor's filter reads a count when it is fingerprinted: the counts it reads are those after the
\* successors before it were counted.
EXTENDS Naturals, TLC
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {a \in SUBSET {1} : TLCGet("generated") = 2})
        \/ (x = 0 /\ x' = 2 /\ y' = {a \in SUBSET {1} : TLCGet("distinct") = 2})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == (x = 1 => y = {{}, {1}}) /\ (x = 2 => y = {{}, {1}})
====
