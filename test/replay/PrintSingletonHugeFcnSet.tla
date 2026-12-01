---- MODULE PrintSingletonHugeFcnSet ----
\* The one function from a huge domain into a singleton, printed in the behaviour: as written, since
\* writing it out needs the domain built (TLC 1.7.4 runs out of memory there and loses the behaviour).
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init == x = 0 /\ y = [(SUBSET (1..25)) -> {1}]
Next == x = 0 /\ x' = 1 /\ y' = y
Inv == x # 1
====
