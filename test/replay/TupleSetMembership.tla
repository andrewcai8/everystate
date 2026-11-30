---- MODULE TupleSetMembership ----
\* TLC 1.7.4 fails on a set in a set of tuples (SetOfTuplesValue.member). A difference tests its sides as
\* TLC's does, so 0.4.1, which answered from the elements it had computed and failed comparing {} with a
\* tuple, and this branch, which fails as TLC does, word the error otherwise (TupleSetMembership.new.out).
EXTENDS Naturals
VARIABLES x, y
Init == x \in 0..1100 /\ y = IF x = 1100 THEN ({0} \X {0}) \ [{0} -> {0, 1}] ELSE {}
Next ==
  \/ /\ x = 1100 /\ ~({} \in y) /\ x' = 1101 /\ y' = {}
  \/ /\ x # 1100 /\ UNCHANGED <<x, y>>
Inv == x = 1100 => y # {}
====
