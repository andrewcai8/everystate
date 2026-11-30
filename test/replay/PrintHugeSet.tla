---- MODULE PrintHugeSet ----
\* Sets too large to print as their elements, held out of the VIEW, printed by PrintT, ToString and the
\* behaviour: TLC prints SUBSET S as written when S has 7 elements or more, and a set of functions, records or
\* tuples of 2000 or more, so none is enumerated (.limit: 3 GB of address space).
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init == x = 0 /\ y = <<SUBSET (1..24), [1..6 -> 1..30], [a : 1..3000], (1..100) \X (1..100), SUBSET (1..6)>>
Next == /\ x < 2
        /\ x' = x + 1
        /\ y' = y
        /\ PrintT(<<"y", y>>)
        /\ PrintT(ToString(y[1]))
Inv == x # 2
====
