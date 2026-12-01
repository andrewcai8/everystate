---- MODULE PrintEmptyHugeProducts ----
\* ToString of products and record sets with an empty factor after or before a huge one: {} as TLC prints
\* it, with nothing huge enumerated; and of SUBSET of one, {{}}.
EXTENDS Naturals, TLC
ASSUME PrintT(<<">>", ToString((SUBSET (1..27)) \X {})>>)
ASSUME PrintT(<<">>", ToString([a : SUBSET (1..27), b : {}])>>)
ASSUME PrintT(<<">>", ToString({} \X (SUBSET (1..25)))>>)
ASSUME PrintT(<<">>", ToString(SUBSET ((SUBSET (1..25)) \X {}))>>)
ASSUME PrintT(<<">>", ToString(<<(SUBSET (1..25)) \X {}, 1>>)>>)
ASSUME PrintT(<<">>", ToString([1..3 -> (SUBSET (1..25)) \X {}])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
