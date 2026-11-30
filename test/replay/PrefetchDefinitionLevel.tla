---- MODULE PrefetchDefinitionLevel ----
\* D is evaluated once, where it is first used: by the first successor's invariant, at level 2, not by
\* fingerprinting the second successor (whose filter reads D) ahead of its turn, at level 1.
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
D == {a \in SUBSET {1} : TLCGet("level") = 2}
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {})
        \/ (x = 0 /\ x' = 2 /\ y' = {b \in SUBSET {1} : Cardinality(D) = 0})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == x = 1 => D = {{}, {1}}
====
