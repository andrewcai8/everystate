---- MODULE PrintSeqEmptyHugeInMessage ----
\* ToString of SUBSET Seq(P), with P an empty product of a huge factor, fails as TLC fails, and its message
\* prints Seq({}) as TLC prints it.
EXTENDS Naturals, Sequences, TLC
ASSUME PrintT(<<">>", ToString(SUBSET Seq((SUBSET (1..25)) \X {}))>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
