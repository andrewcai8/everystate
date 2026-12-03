---- MODULE SetBoundCupEnumeratedNotConverted ----
\* A lazy \cup of 600,000 tuples, 300,000 distinct, enumerated by \E, then inside a larger \cup: an enumeration does
\* not convert it in TLC 1.7.4 (elements() of a SetCupValue with no cupSet is a new Enumerator over both sides), so
\* the larger one is built with the 300,000 duplicates and fails at the 1,000,001st, though this build has the
\* elements cached.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == ((1..300) \X (1..1000)) \cup ((1..300) \X (1..1000))
       IN (\E e \in S : e = <<1, 1>>) /\ Cardinality(S \cup ((1..500) \X (1..1000))) = 500000
====
