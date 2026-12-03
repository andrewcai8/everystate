---- MODULE PrintEmptyHugeInMessage ----
\* ToString of SUBSET (Nat \cup P), with P an empty product of a huge factor, fails as TLC fails, and its
\* message prints P as TLC prints it, {}, without enumerating the huge factor.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString(SUBSET (Nat \cup ((SUBSET (1..25)) \X {})))>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
