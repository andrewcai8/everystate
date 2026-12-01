---- MODULE WorkersInitLevelDefinition ----
\* A definition holds a set filter that reads the level, so a thread that first evaluates it at another
\* level holds other elements (0.4.1's workers do the same). One worker finds the invariant false in an
\* initial state. Since upstream 0.4.5 an initial state is checked as soon as it is found, and with
\* workers too when Init or a check reads the level or has an effect, so the workers find the same
\* initial state false (0.4.1's workers passed the initial states and found Inv false at x = 15).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
D == {e \in SUBSET {0, 1} : TLCGet("level") = 0}
Init == x \in 0..10 /\ y = IF x = 0 THEN Cardinality(D) ELSE 0
Next == x < 20 /\ x' = x + 1 /\ y' = y
Inv == (x = 5 => Cardinality(D) = 0) /\ (x # 15)
====
