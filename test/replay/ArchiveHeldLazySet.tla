---- MODULE ArchiveHeldLazySet ----
\* Two disjuncts assign the same filter, and the first successor holds it as a lazy set, which cannot be
\* serialized; a later step prints a line, an effect, so no new search may print the behaviour. The archive
\* keeps that state as it is and the behaviour is printed from the states the search found in every mode
\* with an archive. Without one (ArchiveHeldLazySet.dropped.out) only the verdict and counts are printed.
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
Init == x = 0 /\ y = {}
Next ==
  \/ /\ x = 0
     /\ \/ (x' = 0 /\ y' = ({e \in SUBSET (0..1) : Cardinality(e) # 1}))
        \/ (x' = 1 /\ y' = ({e \in SUBSET (0..1) : Cardinality(e) # 1}))
  \/ x = 1 /\ PrintT("p") /\ x' = 2 /\ y' = y
Inv == x # 2
====
