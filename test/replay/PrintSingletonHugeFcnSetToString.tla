---- MODULE PrintSingletonHugeFcnSetToString ----
\* ToString of the one function from a huge domain into a singleton fails: writing it out needs the domain
\* built (TLC 1.7.4 fails there too, out of memory).
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString([SUBSET (1..27) -> {1}])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
