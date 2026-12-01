---- MODULE PrintEmptyHugeCross ----
\* A product with an empty factor after a huge one, held out of the VIEW and printed in the behaviour: it is
\* empty, and prints as {} (as TLC prints it) without the huge factor enumerated.
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init == x = 0 /\ y = (SUBSET (1..25)) \X {}
Next == x = 0 /\ x' = 1 /\ y' = y
Inv == x # 1
====
