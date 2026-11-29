---- MODULE MixedCard ----
\* A set literal that mixes strings and tuples, counted. "a" is used first so that the strings' first-use
\* order differs from their order by length. TLC 1.7.4 counts 3 and reports the violation.
EXTENDS FiniteSets
VARIABLE x
Dummy == "a"
S == {"none", "ab", <<"snap", "default">>, "none"}
Init == x = Cardinality(S)
Next == UNCHANGED x
Inv == x # 3
====
