---- MODULE PrintCountOverflow ----
\* TLC counts a set in an int where it prints one: a part whose count passes it (SUBSET of 31 elements or more,
\* a product or a set of functions inside another) fails ToString, even beside an empty factor.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString(((1..100000) \X (1..100000)) \X {})>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
