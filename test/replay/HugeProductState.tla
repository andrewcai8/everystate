---- MODULE HugeProductState ----
\* A step makes x a set of 10^10 pairs. TLC 1.7.4 builds a set of tuples an element at a time to fingerprint
\* the state, and fails at the 1,000,001st (TLCGlobals.setBound): "Attempted to construct a set with too many
\* elements (>1000000)". This build fails at the same element, as the pairs join the set it builds
\* (HugeProductState.limit, .timeout), and reports it without the behaviour, as TLC does
\* (HugeProductState.new.out); 0.4.1 enumerated it and answered, or ran out of memory.
EXTENDS Naturals
VARIABLES x, b
Init == x = {} /\ b = FALSE
Next == \/ ~b /\ b' = TRUE /\ x' = (1..100000) \X (1..100000)
        \/ b /\ UNCHANGED <<x, b>>
====
