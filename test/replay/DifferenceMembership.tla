---- MODULE DifferenceMembership ----
\* TLC 1.7.4 tests both sides of a difference on membership, so 1 \in y is an error here (SUBSET {0, 1}
\* holds no number). 0.4.1 answered from the elements the fingerprint had computed and passed, and failed
\* once the state had been through the queue. DifferenceMembership.new.out is TLC's verdict, in every mode.
EXTENDS Naturals, FiniteSets
VARIABLES x, y

Init ==
  /\ x \in 0..1100
  /\ y = IF x = 1100 THEN (SUBSET {0, 1}) \ (SUBSET {0, 1}) ELSE {}

Next ==
  \/ /\ x = 1100 /\ ~(1 \in y) /\ x' = 1101 /\ y' = {}
  \/ /\ x # 1100 /\ UNCHANGED <<x, y>>

Inv == x = 1100 => Cardinality(y) = 0
====
