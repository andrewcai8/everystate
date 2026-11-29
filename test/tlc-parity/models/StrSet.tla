---- MODULE StrSet ----
\* Strings only: their order of first use (bb, a, ccc, d, ee) is not their order by length (a, d, bb, ee, ccc).
\* Each state holds a subset of Lit, so membership is tested in sets TLC has normalized.
EXTENDS Naturals, FiniteSets
VARIABLE s
Lit == {"bb", "a", "ccc", "d", "ee"}
Init == s = Lit
Next == \E x \in s : s' = s \ {x}
Inv == /\ \A x \in Lit : (x \in s) = (Cardinality(s \ {x}) < Cardinality(s))
       /\ "ccc" \in Lit /\ "d" \in Lit /\ ~("zz" \in Lit) /\ Cardinality(Lit) = 5
       /\ s \subseteq {"ee", "d", "ccc", "bb", "a"}
====
