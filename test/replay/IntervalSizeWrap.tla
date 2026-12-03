---- MODULE IntervalSizeWrap ----
EXTENDS Integers, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == LET c1 == Cardinality((-2147483647 - 1)..2147483647)
            c2 == Cardinality(0..c1)
            c3 == Cardinality((-2147483647 - 1)..c2)
        IN x' = 0 /\ PrintT(Cardinality((1..2147483647) \X (0..c3)))
====