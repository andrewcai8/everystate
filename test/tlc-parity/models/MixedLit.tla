---- MODULE MixedLit ----
\* A set literal of strings and tuples, the shape send-routes used. TLC 1.7.4 reads a string beside a tuple as
\* the tuple of its characters and reports the violation; TLC 1.8 refuses the comparison.
VARIABLE s
Init == s = {"aa", "bb", "cc", "b", "c", <<"a">>, <<"b">>, <<"c">>}
Next == UNCHANGED s
Inv == ~(<<"a">> \in s)
====
