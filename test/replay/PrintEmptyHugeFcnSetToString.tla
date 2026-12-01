---- MODULE PrintEmptyHugeFcnSetToString ----
\* ToString of the functions from a huge domain into an empty range is {} (TLC 1.7.4 runs out of memory
\* building the domain), and of those from an empty product into {1, 2} the empty function.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString([SUBSET (1..27) -> {}])>>)
ASSUME PrintT(<<">>", ToString([(SUBSET (1..25)) \X {} -> {1, 2}])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
