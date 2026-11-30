---- MODULE WorkersInitLevelDefinition ----
\* A definition holds a set filter that reads the level, so a thread that first evaluates it at another
\* level holds other elements (0.4.1's workers do the same). One worker finds the invariant false in an
\* initial state; the workers, whose definition is not yet evaluated, pass the initial states and find
\* it false later. With workers the behaviour is printed from the states the search found, as 0.4.1
\* prints it with 3 workers (WorkersInitLevelDefinition.3w.out). With no archive and every state dropped,
\* the new search with one worker finds another violation, so the search's own verdict and counts follow
\* what it printed, without the behaviour, with a line on standard error (.3w-mb0-noarch.out).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
D == {e \in SUBSET {0, 1} : TLCGet("level") = 0}
Init == x \in 0..10 /\ y = IF x = 0 THEN Cardinality(D) ELSE 0
Next == x < 20 /\ x' = x + 1 /\ y' = y
Inv == (x = 5 => Cardinality(D) = 0) /\ (x # 15)
====
