# Memory per state

everystate used to hold every state it found, in full, until the search ended: 400 B to 3 KB a
state on large models. A model with 141 million states took 57 GB, and models that TLC finishes in
a 6 GB heap ran out of memory at 15.5 GB and at 62 GB. Now a state is held only until it has been
expanded. The states still to be expanded are held within a memory budget and spill to disk past
it, and a counterexample some of whose states were dropped is printed by a new search with one
worker that keeps them all, as 0.4.1 did. Verdicts, state counts, depth and traces are unchanged.
The sections on review rounds 1 to 3 describe a rebuild of dropped states that round 4 replaced.

> On sync/upstream-2 (upstream 0.4.5 rebuilt with the fork's guarantees, steps 1 to 6): the design below is
> back, on upstream's search on value ids, with release 2's archive (origin/main's "Perf 1" section) in front of
> the new search. The sections below up to "Release minds-0.4.1.1" describe release 1's design; "Upstream
> sync" at the end describes steps 1 to 3 and then steps 4 to 6.

## Where the bytes went

Measured with the `memstats` cargo feature: a counting allocator, and `EVERYSTATE_MEM_STATS=1`
prints the live heap bytes per level, split by structure. `-workers 4`. Before is the base commit
(875466d, everystate 0.4.1). After is this branch with `-frontier-mb 2048`.

| extsync-v4 `held` (4,368,726 states, liveness), bytes per state | before | after |
|---|---:|---:|
| fingerprint set | 46 | 23 |
| per-state vectors (window, parent, action; before also level and outdegree) | 46 | 31 |
| recorded graph (liveness) | 162 | 162 |
| serialized states in memory | 429 | 290 |
| states rebuilt as values for liveness | 2,390 | 0 |
| peak live heap | 12,807 MiB | 4,500 MiB |
| peak RSS | 12.5 GiB | 4.0 GiB |

| cross-owner `owner_sends`, bytes per state | before (3.97M states) | after (23.9M states) |
|---|---:|---:|
| fingerprint set | 25 | 17 |
| per-state vectors | 23 | 14 |
| serialized states in memory (the frontier, within the budget) | 1,164 | 89 |
| other (workers, caches, decoded states) | 5 | 63 |
| live heap | 4,616 MiB | 4,189 MiB |

Full states were the bulk: 96% of the live bytes on the safety row, and on the liveness row 62%
during the search and 90% once liveness had rebuilt them. After the change the frontier held in
memory stays within the budget and the workers' memory stays the same whatever the number of
states, so each further state costs its fingerprint-set slot and its vector entries, about 30
bytes.

## The design

- **Visited states.** Each state keeps a fingerprint-set slot (fingerprint and id, linear probing,
  at most three quarters full), its parent's id and the action that reached it. Its level comes
  from the first id of each level, since ids grow with the level in a breadth-first search.
  Outdegrees are kept as a histogram.
- **States held.** `Checker::states` is a window over ids `base..`. A state leaves it once it has
  been expanded. A state is held as a value or serialized in the `Queue` (src/queue.rs). The
  parallel search's states are always serialized there. The sequential search serializes the
  states it finds once those held as values would pass the budget.
- **Spill.** The queue holds batches of consecutive states. A batch closed while the batches in
  memory are over the budget goes to a temporary file, unlinked as soon as it is created. The
  batch is read back when the search reaches it, and a file is dropped once none of its batches is
  held, so the disk holds about what the frontier does. The budget is `-frontier-mb N`, by default
  a quarter of the memory available to the process (MemAvailable, capped by the cgroup limit). A
  parallel level is searched one batch at a time, so only one batch of the frontier has to be in
  memory.
- **Traces.** A behaviour whose states are all still held is printed from them: they are the
  states the search found. That is so when the search kept every state from the start (liveness,
  `-dump`, a specification that is order-dependent from ASSUME or its initial states on, see below,
  and the WebAssembly build, which keeps every state as 0.4.1 did) or met the violation before it
  dropped any. Otherwise (a state on the behaviour was dropped, or workers took part in the search)
  the report is printed by a new run of the same binary (`cli::exact_run`): the first run execs
  this program with the hidden flag `-exact-report FILE`, a process that holds only what FILE holds
  (the first run's report without the behaviour, its exit status and what it found) and runs the new
  search as its child (`-exact-child`), with one worker, every state held as a value from the start, no spill
  (`checker::KEEP_ALL`, an unlimited budget), which is how 0.4.1 holds them. Its caches (the
  definitions, the function memos, the step cache, the elements of lazy sets) start empty and fill
  as the search's own did, so what it prints is what 0.4.1 prints with one worker, by construction.
  Evaluation is not a pure function of the state, and no rebuild inside the search's process could
  give those caches the history they had: four reviews each found another cache that a replay of
  the steps or an in-process rerun saw filled otherwise. The new run reads the same specification
  (it checks a hash of the configuration and the module sources, else gives up), prints nothing until
  its report, and its report (verdict, behaviour, counts, exit status; "Finished in" counts from the
  first run's start) is printed after the first run's own output (header, what the search printed,
  progress), only if it found what the first run found: the same kind of verdict, property, message
  and counts, reached at the same point of the first run's output (the initial states printed, the
  temporal checking started). The child's output is held until it ends, and printed only if its last
  line says it printed a report; anything else (a setup error once the specification was edited, a
  panic, a signal, its memory or time limit, another result) prints the first run's report with a
  line on standard error and the first run's exit status. The exec frees the first run's states.
- **When there is no new run.** If the specification ran a command, wrote or appended to a file
  anywhere (its constants, the actions it is split into, its symmetry set, an ASSUME, a step, a
  temporal property; every evaluator's host is `host::Watched` from `model::build_model` on) or read
  the clock (`intern::unrepeatable`, which nothing clears), a new run would do it again or see
  another time; if the new run passes its memory cap (nine tenths of the memory available when it
  starts, or EVERYSTATE_TRACE_MB) or its time limit (60 s plus three times the first run's time times
  its workers, or EVERYSTATE_TRACE_TIMEOUT), both enforced by the process that waits for it, fails, or
  finds another result: the verdict and counts are printed without the behaviour and a line on
  standard error says why. That report is built from the result with no behaviour, so it evaluates
  nothing of the specification (an ALIAS was evaluated there once, and printed or ran its commands
  twice). With workers and every state held, a search that ran a command prints the behaviour the
  workers found, from the states it holds. Never a behaviour that is not the search's own or the new
  run's, and never a verdict but the search's.
- **Evaluation.** Every evaluation starts at call depth 0, and a failed one no longer leaves the
  depth raised (it did, so an evaluation after an invariant failed deep in a recursion hit the
  recursion limit). Whether a state is in the model (constraints at the successor's level, action
  constraints at the parent's) is one function for the search loop and the workers.
- **Sets read back from the queue** have lost what their elements' caches held, and membership no
  longer depends on those caches but for a filter, so a set answers the same in memory and read back.
  The rules are TLC 1.7.4's, read from its classes (Tool's \cap, \cup and \, SetEnumValue,
  IntervalValue, SetCupValue, SetCapValue, SetDiffValue, UnionValue, SetOfTuplesValue,
  SetOfRcdsValue, Sequences, ModelValue): `A \ B` with an explicit A (an enumeration or an interval),
  `A \cap B` with an explicit side (the left one first) and `A \cup B` with two explicit sides are
  reduced when built (`eval::set_cap`, `eval::set_union`); `A \cup B` with one explicit side is that
  side if it is empty, else a union that asks it first; otherwise a difference, intersection, union or
  UNION is kept, and a membership test asks its parts in order (left, then right; UNION's sets in
  order) however often its elements were computed. A filter answers from its elements once they are
  known, as TLC's once converted. In a set of tuples or sequences a string is the tuple of its
  characters; a set of records, tuples or sequences fails on a value TLC converts to none of them (a
  function whose domain holds only numbers is in no set of tuples); a typed model value fails in all
  of them, in an interval and in Nat, Int and STRING, and an untyped one is in none. The queue writes
  a union, intersection or UNION as it is and computes nothing on reading. Everything else a cache
  holds changes only speed.
- **With workers**, the verdict and counts are the search's, and what it printed up to the
  violation (initial states, progress, the start of the temporal checking, PrintT) is its own; the
  report of the violation is one worker's when the new run finds the same violation with the same
  counts at the same point, and otherwise the search's own report without the behaviour, with a line
  on standard error. A search that finds no violation reports what the workers found. Each can
  differ from one worker's in the way 0.4.1's workers do: each thread has its own step cache, which
  finds an entry by the values a step reads, so `z' = y` gives one thread `1..3` and another
  `{1, 2, 3}`, and a step that reads ToString(z) is taken by one and not the other; and each thread
  caches a definition when it first evaluates it, so a filter reading TLCGet("level") holds other
  elements. With one worker both are 0.4.1's.
- **Order-dependent specifications.** Once the search evaluates something whose result depends on
  the order of exploration or on the outside world (TLCSet, TLCGet of a register or statistic,
  RandomElement, JavaTime, a file read, written or tested for, a command run), every state from then
  on is kept. ASSUME counts too, so a specification that is order-dependent from ASSUME or its first
  states keeps every state and its behaviours are printed from them, as 0.4.1 printed them and
  without running anything again.
- **Liveness and `-dump`** need the whole graph, so they keep every state, serialized and spilled
  past the budget. They no longer rebuild every state as a value at the end of the search. Liveness
  decodes states through a table sized by the budget. When all decoded states fit, each is decoded
  once, as before. When they do not, memory stays within the budget and some states are decoded
  again.
- **Simulation and `conform`** keep their own paths (a behaviour at a time).
- `-workers N` gives the same ids, counts, traces and graph as one worker, as before.

## Measurements

### Large models

Modal xlarge copies (inside: `nproc` 2, `free` 12.7 GiB, no cgroup files; 0.4.1 reached 38.5 GB
in one, so the real limit is higher), `-workers 8`, run by `es-compare.ts` (verdict, states, wall
seconds, peak RSS in MiB from `getrusage`). Before is the pinned 0.4.1 binary. After is this branch's
release build with `-frontier-mb 2048`. "Spill" is the peak growth of the temporary filesystem.

| row | states | verdict | before RSS, s | after RSS, s | spill | bytes/state |
|---|---:|---|---:|---:|---:|---:|
| connector-leader `holder_one_leader` | 141,151,458 | pass | 57 GB (earlier run) | 8,003, 231 s | 0.94 GB | 404 → 59 |
| owner-effects `mind_live` (liveness) | 3,923,191 | pass | killed at 15.5 and 62 GB | 6,989, 246 s | 4.39 GB | > 15,800 → 1,868 |
| wa-live `design` (liveness) | 10,172,852 | pass | killed at 15.5 and 62 GB | 7,957, 372 s | 2.86 GB | > 6,100 → 820 |
| cross-owner `owner_sends` | 27,293,164 | pass | 38,502, 383 s | 3,562, 360 s | 2.18 GB | 1,479 → 137 |
| extsync-v4 `held` (liveness) | 4,368,726 | pass | 12,820, 85 s | 4,164, 96 s | 0 | 3,077 → 999 |
| extsync-v4 `held`, default budget | 4,368,726 | pass | | 8,605, 88 s | 0 | 2,065 |

Where both ran, the state counts and verdicts are the same. The "before" times and the "after"
times of a row come from the same copy, run one after the other. A liveness model under a small
budget decodes states again during the liveness check: extsync-v4 `held` takes 96 s at 2 GB and
88 s at the default budget, against 85 s before. On a 501,490-state liveness row of v4-postgres,
`-workers 4` on a shared 32-core host: 35.7 s and 1,739 MiB before; after, 23.4 s and 1,776 MiB at
the default budget, 36.3 s and 502 MiB at `-frontier-mb 256`, 49.8 s and 242 MiB at 64.

### Benchmark

`scripts/bench.mjs` models, release builds of the base and of this branch, one worker, median of 3,
both orders on the same Modal copy:

| model | base s | new s | new s (new first) | base s (new first) | RSS base / new MiB |
|---|---:|---:|---:|---:|---:|
| ACP_SB_TLC | 0.17 | 0.18 | 0.17 | 0.17 | 29 / 16 |
| StaleShrinkV6Wait2x | 0.16 | 0.16 | 0.16 | 0.16 | 29 / 17 |
| Barriers | 1.19 | 1.19 | 1.19 | 1.20 | 23 / 15 |
| SimpleRegular | 2.08 | 2.03 | 2.04 | 2.22 | 163 / 43 |
| Paxos | 0.39 | 0.40 | 0.40 | 0.39 | 52 / 50 |
| VoteProof | 3.46 | 3.41 | 3.46 | 3.45 | 18 / 15 |
| MCNanoMedium | 8.90 | 8.99 | 9.02 | 8.94 | 617 / 184 |
| MCBakery | 5.05 | 4.98 | 4.88 | 4.87 | 214 / 195 |
| MCLamportMutex | 6.53 | 6.18 | 6.11 | 6.41 | 533 / 83 |
| MCbtree | 7.30 | 7.18 | 7.22 | 7.26 | 195 / 45 |
| GameOfLife | 5.81 | 5.77 | 5.84 | 5.82 | 37 / 36 |

The largest slowdown is 1% (MCNanoMedium). Counts agree on every model.

### Same results

The whole output of a run (verdict, counts, depth, outdegree, every trace state and action), apart
from times, is byte-identical between the base and this branch:

- tlaplus/Examples, the 149 exhaustive-search models up to 30 s: 149 of 149, at one worker, at
  `-workers 4` with the parallel search forced on and `-frontier-mb 0` (every batch but the oldest
  spills), and at one worker with `-frontier-mb 0`. The manifest check (`npm run
  conformance:examples`, 5 s) gives 121 of 122 for both, the one failure being EWD998ChanTrace,
  whose trace file the checkout lacks.
- TLC's test-model directory, 423 configurations: identical on every one the base finishes within
  60 s (418 or 419 per configuration, the same three configurations).
- The pstack statechart corpus: 33 of 33.
- 157 rows of the Minds formal suite (134 violating rows, two per promise, and 23 larger passing
  rows), in the same configurations.
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27.

## Exact traces (review round 1)

A review found traces that the rebuild got wrong or could not take: under a VIEW, Init reading
TLCGet("level") printed states no behaviour has (the rebuild ran Init at level 1, the search at
0), and without a VIEW the same mismatch panicked; a file read before the specification wrote
it, and JavaTime in Init, did the same; a failed recursion left the call depth raised, so the
rebuild of a recursive Init hit the recursion limit; a liveness search with no state panicked.
The design changes are in "The same context", "The same state" and "If a rebuild fails anyway"
above. `test/replay.mjs` (in `npm test`) runs those cases and the review's suite with one worker,
`-frontier-mb 0`, 4 workers and the rerun, against what 0.4.1 printed; its eight repros fail on
c667a51 and pass now.

Measured again after the fix (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, two runs
each, alternating; c667a51 is the branch before the fix):

| row | states | c667a51 RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| extsync-v4 `held` (liveness) | 4,368,726 | 4,163 / 4,188, 101 / 78 | 4,165 / 4,168, 82 / 82 | 1,000 |
| cross-owner `owner_sends` | 27,293,164 | 3,567 / 3,561, 275 / 279 | 3,547 / 3,566, 269 / 267 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 349 / 353 | 349 / 352 | 244 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 495 / 480 | 498 / 500 | 200 |

The full fingerprints cost 8 bytes a state under a VIEW or SYMMETRY (up to twice that while
their vector grows) and nothing otherwise. Benchmark models, one worker, median of 3, both orders,
twice (Modal copy): every model within 1.5% of 0.4.1 and of c667a51; MCNanoMedium, the one with a
VIEW, is 1.4% slower than c667a51 (hashing every new state's variables once more) and the same as
0.4.1.

Whole outputs again byte-identical to 0.4.1, apart from times:

- tlaplus/Examples (149 models up to 30 s): 149 of 149 at one worker, at `-frontier-mb 0`, at
  `-workers 4 -frontier-mb 0` with the parallel search forced on (against 0.4.1 at `-workers 4`),
  and with `EVERYSTATE_REBUILD=rerun`.
- TLC's test-model directory (423 configurations, 60 s): 418 or 419 identical per configuration;
  the rest are a model 0.4.1 runs out of memory on that now runs to the time limit
  (InfiniteStateSpace), a model both run out of memory on at different allocation sizes
  (Github710b), three both time out on, and EWD840 at `-workers 4 -frontier-mb 0`, which takes
  3 min 24 s here and on c667a51 (53 s at the default budget, 55 s at `-frontier-mb 16`).
- 164 Minds formal rows (134 violating, two per promise, and 30 larger passing ones) at one
  worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and (violating rows) the rerun: 626 of 626.
  The four largest violating rows of send-once, the promise with a VIEW (1.3 to 3.2 million
  states), at one worker, `-frontier-mb 0`, `-workers 4` and the rerun: 16 of 16, the two
  largest compared without their once-a-minute progress lines.
- `scripts/fuzz-specs.mjs`, 300 random specifications: 298 identical (2 time out on both) at one
  worker, `-frontier-mb 0` and the rerun. The pstack statechart corpus: 33 of 33.
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay 17 of 17.

## Exact verdicts (review round 2)

A second review found two defects the first round's fixes brought in:

- **The full fingerprint enumerated lazy sets.** It was taken with `value_word`, which enumerates
  a lazy set and caches its elements. On a variable the VIEW leaves out, 0.4.1 never enumerated
  the set at discovery, so a set filter's predicate ran at level 1 instead of when the
  specification first asked for its elements, at another level and with other registers. Verdicts
  went wrong both ways: `y = {s \in SUBSET {1} : TLCGet("level") = 1}` with `Inv == x = 2 => y =
  {{}, {1}}` was reported as passing where TLC and 0.4.1 report Inv violated, and a filter that
  sets a register failed an invariant that 0.4.1 passes. A filter's PrintT printed before the
  search instead of with the trace, and SUBSET (1..22) took 1.2 GB where 0.4.1 takes 8 MB. Now the
  full fingerprint evaluates nothing ("The same state" above).
- **The exact fallback re-ran ASSUME and ran in the search's final context.** `rerun` evaluated
  ASSUME again: a TLCSet there counted twice (an ALIAS printed the register as 2), an ASSUME that
  read its register back, or a file the search had since overwritten, failed and the trace was
  lost, and an IOExec ran its command twice. It also ran with the registers and the stop request as
  the search left them: an invariant that set TLCSet("exit", TRUE) stopped it before it found the
  states. Now the order-dependence flag is cleared before ASSUME, the rebuild runs in the context
  saved after ASSUME, the rerun starts after ASSUME, and the muted host runs no command ("The same
  context", "If a rebuild fails anyway" and "Order-dependent specifications" above).

Looked at for the same kind of defect, the rebuild and the full fingerprint evaluate only what the
search evaluated on the same states, at the same level and in the same context: Init, the
successors of a rebuilt state, the constraints, and the VIEW or symmetry fingerprint. The queue,
the workers, `-dump` and liveness serialize and decode states structurally (a set filter is never
serialized, so a state holding one is held as a value) and size them without enumerating. A state
decoded from the queue has lost the elements its lazy sets had cached, so a big SUBSET held in
serialized states is enumerated again where 0.4.1 enumerated it once: the same values, more time.
Under EVERYSTATE_CACHE_STATS the step statistics count the rebuild's evaluations too.

`test/replay.mjs` runs 13 more cases (30 in all), with 3 workers instead of 4, compares what a case
writes to `side.log`, and runs a case with a `<Case>.limit` file in that much address space on
Linux (ViewSubsetHuge: 3 GB, in which dab87ae, the branch before this round, runs out of memory).
All 13 fail on dab87ae; the earlier 17 still pass.

Measured again (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, dab87ae and now alternating,
two runs each); no row with a VIEW falls back to keeping every state:

| row | states | dab87ae RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| cross-owner `owner_sends` | 27,293,164 | 3,543 / 3,547, 371 / 361 | 3,544 / 3,545, 360 / 361 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 349 / 352, 10.4 / 10.3 | 353 / 353, 10.4 / 10.4 | 246 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 491 / 499, 21.3 / 21.3 | 491 / 497, 21.4 / 21.4 | 198 |

Benchmark, one worker, median of 3, both orders: MCNanoMedium (VIEW) 13.11 / 13.14 s against
dab87ae and 188 MiB in all runs (615 MiB for 0.4.1); MCbtree, MCBakery and MCLamportMutex within
1% of dab87ae and of 0.4.1.

Whole outputs again byte-identical to 0.4.1, apart from times: tlaplus/Examples 149 of 149 at one
worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and the rerun; TLC's test-model directory
419, 418, 418 and 419 of 423 in those four ways, the rest the same models as in round 1; 134 violating
Minds rows at one worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and the rerun, 536 of
536, and 30 passing rows at the first three, 90 of 90; send-once's four largest violating rows in
four ways, 16 of 16. `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay
30 of 30. At most eight tlaplus/Examples modules (a grep of their ASSUME lines) have an ASSUME
that evaluates something order-dependent; those now keep every state, as 0.4.1 did. No Minds
model has one.

## Exact traces (review round 3)

A third review found the second round's full fingerprint deciding by what had been cached:

- **Wrong and lost traces.** `known_word` gave a word or gave up depending on the elements a lazy
  set had cached and the hashes cached in values, filled by whatever had evaluated the set (an
  action property, an invariant, another worker) in that thread, and lost when a state was
  serialized. The search and the rebuild then disagreed on one state. With `y = SUBSET {0, 1}` shared
  through a LET by three successors of a state, the first of which an action property enumerated,
  and `y = {{}, {0}, {1}, {0, 1}}` written out in the third, the search recorded the second; the
  rebuild, in which nothing had enumerated the set, rejected it and accepted the third, whose value
  word is the same, and the trace went on with `ToString(y) = "SUBSET {0, 1}"` from a state where it
  is false: not a behaviour of the specification. The same with workers, spilled states and the
  rerun lost the trace instead. Now the full fingerprint is how the state is represented
  (`rep_word`, "The same state" above), the same wherever and whenever it is taken.
- **A failed replay reached the rerun.** The context the search started in was put back before the
  replay only, so a replay that set TLCSet("exit", TRUE) on a branch only the wrong state takes
  stopped the rerun, and the trace was lost. Both ways start from it now.
- **An interval was walked through.** `y = 1..50000000` under a VIEW took 0.35 s a state, hashed
  number by number; its representation is its two bounds (3 ms for the whole run, as 0.4.1).

Does the representation decide what follows from a state? Printing does: ToString, PrintT and the
trace print an interval as `lo..hi`, SUBSET b as `SUBSET b`, a function or record set as such, and a
union, intersection, difference or filter as its elements, which for all but a filter follow from
its parts. Elsewhere a value's caches change only speed and, in one place, an error message: a
membership test in a union, intersection or difference uses its cached elements if it has them and
its parts otherwise, which word a type error differently. Two caches give a value another
representation:

- A LET whose value is a set filter keeps the filter's elements, computed in the context of its
  first evaluation, and gives those afterwards. The first evaluation's state holds a filter and is
  kept with every later one.
- 0.4.1's step cache finds an entry by the values of what a step reads, so a state can get the
  successors of an equal state represented otherwise: with `y` = `1..3` in one initial state and
  `{1, 2, 3}` in another, `z' = y` gives `z = 1..3` in both, which TLC would print as `{1, 2, 3}` in
  the second. This is 0.4.1's behaviour and is kept; past its warm-up whether a step uses the cache
  is decided by timing, so such a specification's output is not fixed even in 0.4.1. Under a VIEW a
  rebuild that meets the other representation no longer accepts it and takes the trace from the
  rerun, whose cache starts empty as the search's did. Without a VIEW or SYMMETRY the fingerprint is
  of values and the rebuild takes the first successor that has it, the one the search took, unless
  the step cache has since replaced the entry that gave it (a follow-up, not seen in any corpus).

Value hashing now caches a composite's hash in the composite only when every set in it is
explicit, where value and representation have one word, so `rep_word` can read it. The words of a
composite with an interval or a lazy set inside, if it has eight parts or more, go to two small
tables of each thread, one per word, by address with a weak reference so that the address is not
reused while the entry lives (4096 entries each); a smaller one is hashed again. Fingerprints are
unchanged.

`test/replay.mjs` runs 14 more cases (44 in all) and two more modes, 3 workers and the rerun each
with every state spilled, which three of the lost traces needed; a `.timeout` file stops a case (the
interval of ten billion numbers, 20 s). On 0a94896 13 cases fail every time and one most times
(which worker finds the state decides); all pass now.

`test/replay-fuzz.mjs` (`npm run fuzz:replay`) generates specifications aimed at this class and
compares the whole output with 0.4.1's at one worker in the six modes: a VIEW (or SYMMETRY) that
leaves out the variable holding the sets; successors of one state with the same view holding a lazy
set (SUBSET, \X, [D -> R], a record set, an interval, a filter, a union or difference of them)
shared through a LET or a top-level definition, and the same set written out as its elements, worked
out by the generator so that nothing evaluates the lazy one; later steps that read the
representation (ToString, PrintT, TLCSet("exit", TRUE) on the branch only a wrong state takes);
action properties, invariants and guards that enumerate the set; TLCGet and TLCSet; an ALIAS; up to
1100 initial states, past the 1024 at which the sequential search starts spilling. Half follow the
shape a wrong or lost trace needs, half are drawn freely.

On Modal copies: 50,000 specifications (seeds 31 and 32, 25,000 each), 49,987 identical in all six
modes; the other 13 differ only with 3 workers, and there 0.4.1 with 3 workers prints the same (each
has a definition `{e \in [D -> R] : TLCGet("level") > 1}`: a thread caches a definition when it
first evaluates it, so a worker enumerates the filter at another level than the main thread does;
the fuzzer counts these apart). On 0a94896, the first 5,000 of each seed: 121 of 10,000 differ, in
every class above (wrong states at one worker, lost traces with spilling, workers and the rerun).

The whole outputs, apart from times, are again those of 0.4.1, on Modal copies: tlaplus/Examples
149 of 149 at one worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` (against 0.4.1 at
`-workers 4`) and the rerun; TLC's test-model directory 419, 418, 418 and 419 of 423 those four ways,
the rest the models of rounds 1 and 2 (EWD840 at `-workers 4 -frontier-mb 0` takes 201 and 203 s
here, 207 and 210 s on 0a94896, past the 60 s limit, and prints what 0a94896 prints); 134 violating Minds rows
at one worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0`, the rerun, and the rerun with
`-frontier-mb 0`, 670 of 670, and 30 passing rows the first three ways, 90 of 90; send-once's four
largest violating rows four ways, 16 of 16. `npm test`: 42 of 42, community fixtures 21 of 21,
workers 27 of 27, replay 44 of 44.

Measured again (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, 0a94896 and now alternating,
two runs each); the numbers are those of round 2:

| row | states | 0a94896 RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| cross-owner `owner_sends` | 27,293,164 | 3,544 / 3,543, 362.6 / 362.7 | 3,551 / 3,548, 361.5 / 364.5 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 355 / 343, 10.5 / 10.5 | 347 / 352, 10.4 / 10.3 | 244 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 494 / 493, 21.4 / 21.7 | 491 / 494, 21.2 / 21.1 | 198 |

Benchmark, one worker, median of 3, both orders, in the same copy: MCNanoMedium (VIEW) 13.14 and
13.00 s against 13.11 and 13.03 s for 0a94896 and 13.04 and 13.12 s for 0.4.1, 188 MiB (615 MiB for
0.4.1); MCbtree, MCBakery and MCLamportMutex within 1.5% of both. A composite holding an interval,
hashed once per state: a function of 300 such records takes 91 ms (92 ms on 0a94896), 104 ms with a
VIEW (104 ms); with `-frontier-mb 0`, where no state read back has a cached hash, 1.84 to 1.89 s
(1.80 to 1.81 s), and EWD840 at `-workers 4 -frontier-mb 0` 201 and 203 s (207 and 210 s).

A budget of a few megabytes makes small batches: `-frontier-mb 0` (every batch but the oldest
spills, for testing) searches a parallel level 4 KB at a time. Spill files go to `TMPDIR`; on a
tmpfs they take memory as well.

## Exact traces (review round 4)

A fourth review found wrong and lost traces again, each from a cache the earlier rounds had not
looked at: a definition holding a set filter whose predicate reads TLCGet("level") (`Def::cache`,
`LazyFcn::memo`), filled after the first states were dropped, so the replay and the in-process rerun
saw another `{} \in D` than the search did; 0.4.1's step cache, which finds a successor by the values
a step reads, so `z' = y` gives `1..3` where y is `{1, 2, 3}`, a step the replay, whose cache was cold,
could not take again; and set caches the queue drops, so that `~(1 \in y)` answered otherwise once a
state had been spilled. Evaluation is not a pure function of the state, so no rebuild could give
those caches the search's history. The design changed instead ("Traces" and "When there is no new
run" above): the search decides the verdict and counts as before, and a behaviour some of whose
states it dropped, or that workers found, is printed by a new run of the same binary with one worker
that holds every state from the start, as 0.4.1 does. A new process starts with cold caches and
fills them as the search did, so its report is what 0.4.1 prints with one worker. The replay, the
in-process rerun, the representation words (`rep_word`, `known_word` and their tables), the full
fingerprints, the saved evaluator contexts, the muted host and `EVERYSTATE_REBUILD` are gone:
664 lines of src/ went and 491 came (value.rs is 0.4.1's again but for set membership; the new run
is most of cli.rs's 235), and against 0.4.1 the branch now adds 945 lines net where aca0f15 added
1,118.

Two refinements came from measuring it: the first search execs the new one, so nothing of it stays
in memory beside it, and while the states found take less than a sixteenth of the queue's budget
(at most 256 MB) none is dropped, so a small violating model prints its behaviour from its own
states with no new search.

Set membership, the third finding, is not a trace bug: in memory 0.4.1 answered where TLC 1.7.4
fails. TLC's verdicts, taken first (`P3a`: `(SUBSET {0, 1}) \cap {}` held in a state, `1 \in y`
passes under TLC and 0.4.1; `P3d`: `(SUBSET {0, 1}) \ (SUBSET {0, 1})`, fails under TLC, passes
under 0.4.1) and probes of every lazy kind, in a state and not, were read as TLC testing both sides
only for a difference and a union, an intersection, a UNION and a filter in a state answering from
their elements once converted. That was wrong for all but the filter (review round 5): TLC's union,
intersection and UNION always test their parts, and P3a passes because TLC reduces
`(SUBSET {0, 1}) \cap {}` to `{}` when it builds it. So a difference tests both sides whatever it
holds, and (round 4 only) a union, intersection or UNION was written to the queue with its elements
computed and read back with them computed again, which answered FALSE where TLC fails. Testing a difference's sides then answered FALSE where TLC fails for a set, a number or a
record in `S \X T`, anything but a record in `[f : S]` and a set, a number or a record in Seq(S),
which everystate had always done; these now fail as TLC's do (probed against TLC; functions and
strings there still answer FALSE, where TLC fails on some).

Tests. `test/replay.mjs` runs its cases in four modes (one worker, `-frontier-mb 0`, 3 workers, 3
workers with `-frontier-mb 0`), with 13 new cases, 57 in all: eleven round-4 repros, one for a
command run after states were dropped (no behaviour printed, a line on standard error, in the modes
that drop states) and one for membership in a set of tuples (TLC's verdict). Eight of the new
cases fail on aca0f15: five of its bugs, and the three where this branch prints otherwise by design. Every repro of rounds 2, 3 and 4 (130 specifications
under `tmp/r2-verify`, `r3-verify` and `r4-verify`) gives 0.4.1's one-worker output in the four
modes, but P3d, which gives TLC's error. `test/replay-fuzz.mjs` has three more families: a set
filter definition, or a function of one, reading TLCGet("level"), tested for membership at one level
and enumerated at another; z' = y across a lazy set and its elements, read with ToString, with up to
1100 initial states so that the step cache warms; intersections, differences and unions of lazy sets
in a state, tested for membership with values of other types, past the 1024 states at which the
search spills. A violating specification must give 0.4.1's one-worker output in every mode; with
`--tlc`, one printed the same in every mode but not as 0.4.1 prints it counts as TLC's when its kind
of verdict and its counts are TLC's.

On Modal copies, seeds 41 and 42, 12,500 specifications each, the final build: 0 differences in
25,000. Counted apart, as the fuzzer's header says: 525 the same in every mode where TLC's verdict
differs from 0.4.1's (423 with TLC's kind of verdict and counts, 102 failing as TLC does at another
step); and with workers only, 197 passing ones as 0.4.1 with 3 workers prints them, 161 whose verdict
with workers is 0.4.1's with workers but not its one worker's (the step cache: TLC's verdict is the
workers' in 117, one worker's in 37, and an error in 7), 322 violating ones whose report is one worker's but whose search printed what
0.4.1's workers print, and 27 with a definition holding a level-reading filter. On aca0f15 the first 5,000 of seed
41: 197 differences, 50 of them traces lost ("could not be rebuilt"); with one worker 50 from a
level-reading filter definition and 35 from the step cache, 41 only once spilled from a lazy
intersection or difference, the rest only with workers.

The whole outputs, apart from times, on Modal copies of the final build:

- The Minds formal rows: the 134 violating rows at one worker, `-frontier-mb 0`, `-workers 4` and
  `-workers 4 -frontier-mb 0`, all against 0.4.1 at one worker, 536 of 536; 30 passing rows the
  first, second and fourth way, 90 of 90; send-once's four largest violating rows four ways, 16 of 16.
- tlaplus/Examples (149 models up to 30 s): 149 of 149 at one worker, at `-frontier-mb 0`, at
  `-workers 4 -frontier-mb 0` against 0.4.1 at one worker (`engine-diff.mjs --no-worker-note`, which
  drops the line saying the search goes on with one worker) and against 0.4.1 with 4 workers.
- TLC's test-model directory (423 configurations, 60 s): 418 identical in each of the four ways, the
  rest the models of earlier rounds (Github710b and InfiniteStateSpace run out of memory or time,
  EWD840 at `-workers 4 -frontier-mb 0` past 60 s, three both time out).
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay 57 of 57.

Cost, on a Modal xlarge copy (rows-cost.ts, median of three runs, peak RSS from wait4, which a
process keeps across exec). The 134 violating rows against 0.4.1 at one worker:

| run | total s (0.4.1: 50.3) | rows over 2x and 50 ms longer | worst row | peak RSS above 0.4.1's |
|---|---:|---:|---|---:|
| one worker | 82.9 (1.65x) | 1 | connector-leader `mutant_take_per_run` 5.94 -> 12.02 s (2.02x) | 0 of 134 |
| `-frontier-mb 0` | 102.4 (2.04x) | 25 | the same row 2.38x | 0 of 134 |
| `-workers 4` | 65.3 (1.30x) | 0 | | 23 (0.4.1 with 4 workers: 28) |
| `-workers 4 -frontier-mb 0` | 109.9 (2.19x) | 26 | the same row 2.45x | 9 |

At one worker the 127 rows under a second take 1.02x to 1.15x (their states are all kept, and none
needs a new search); the seven over a second, whose states pass the keep budget, take 1.70x in
all. `-frontier-mb 0` drops every state, so every violation takes the new search, at its start-up
cost on the small rows. With workers the report comes from one worker: against 0.4.1 with 4 workers
the time is 3.51x. Before the exec and the keep budget (25b3b7c, a spawned new search and every state
dropped) one worker took 1.81x, 16 rows over 2x, and the waiting first search added 13 to 19 MB.

Passing rows, `-workers 8 -frontier-mb 2048`, aca0f15 and this branch alternating, two runs each:

| row | states | aca0f15 RSS MiB, s | now RSS MiB, s |
|---|---:|---:|---:|
| cross-owner `owner_sends` | 27,293,164 | 3,549 / 3,546, 271 / 294 | 3,549 / 3,553, 283 / 274 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 355 / 356, 7.4 / 7.9 | 343 / 341, 8.0 / 7.8 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 494 / 498, 15.0 / 15.1 | 480 / 482, 16.0 / 16.1 |

The two VIEW rows again, run directly three times each in one copy, aca0f15 and this branch in
turn, with EVERYSTATE_PAR_DEBUG: `gpt_mail_legacy` 15.26 / 15.12 / 15.22 s against 14.75 / 14.64 /
15.01 s, `person_gmail` 7.47 / 7.44 / 7.70 s against 7.18 / 7.17 / 7.38 s, the same levels and states
searched by the workers and none handed back, and about 3% less CPU in the workers; the 6% above
was the copies, not the build.

WASM: the WebAssembly build cannot start a process, so it keeps every state (`KEEP_ALL`), as 0.4.1
did, and prints every behaviour from them.

## The seams of the new run (review round 5)

A fifth review found five defects, each where the new run of round 4 meets the rest:

- **A lost verdict.** If the specification, a module or the configuration was edited into a broken
  file while it was checked, the new run's setup failed behind its closed output, printed nothing and
  exited 150 or 151, and the saved report was gone. Now the process the first run execs holds that
  report and runs the new search as its child; the child's output is held until it ends and printed
  only if its last line, a word only that process knows, says it printed a report. Whatever else
  stops the child (a setup error, a panic, a signal, its memory or time limit, which the waiting
  process enforces, so the checker no longer polls them) prints the saved report with a line on
  standard error and the first run's exit status. The failure printing nothing is gone by
  construction, not by a check for each cause.
- **An ALIAS evaluated twice.** Building the saved report under `-workers N` printed the behaviour
  the workers found, so an ALIAS that printed or ran a command did it there and again in the new run.
  The saved report now has no behaviour, so it evaluates nothing of the specification.
- **Effects outside the search.** `Watched`, which notes a command run or a file written, covered
  only `Checker::run`, so one in a constant (`CONSTANT C <- Op`), the set an action is split over, the
  symmetry set or a temporal property (prepared before the search, checked after it) went unnoticed
  and the new run did it again. Every evaluator's host is `Watched` from `model::build_model` on, and
  nothing swaps it back or clears the mark; a worker's refused effect is not noted.
- **Membership where TLC errors.** Round 4 read TLC's behaviour from probes, wrongly. Its classes say:
  a union, intersection or UNION always tests its parts; `A \cap B` and `A \cup B` with an explicit
  side are reduced when built (Tool's \cap and \cup, SetEnumValue.cap/cup, IntervalValue.cap/cup); a
  string is a tuple of characters; a typed model value fails in sets of tuples, records, functions and
  sequences, intervals, Nat, Int and STRING ("Sets read back from the queue" above). Round 4 computed
  a union's elements again on reading a state and answered FALSE where TLC fails; it no longer does,
  and computes nothing on reading (review follow-up 6).
- **Stdout stitched across the exec.** With workers the first run printed its phase lines, and the new
  run's report could contradict them: a second "Computing initial states...", other counts than the
  progress line's, or a pass after the search had found a violation. The new run now prints its report
  only for what the search found, the same kind of verdict, property, message and counts at the same
  point of the output, and never a verdict but the search's ("With workers" above, the README and
  `--help`).

Lines of src/: 497 added, 245 removed (cli.rs: the supervisor and what the child must find; value.rs:
TLC's membership; checker.rs: the limits polled in the search loop, gone).

Tests. `test/replay.mjs` runs 13 more cases (70 in all), each of which fails on 95bf3d3: four
specifications edited into broken files or deleted mid-run (`<Case>.mutate`), in text and JSON; two
ALIASes that print and run a command; six commands or writes in a constant, an action split, a
symmetry set and three temporal properties; and the level-reading definition of S9a. The harness
compares a case with `<Case>.<mode>.out` in one mode, keeps side.csv, and takes flags per case.
`test/membership.mjs` (in `npm test`) checks 2832 cells against TLC 1.7.4's verdicts in
`test/membership.tsv`: 24 values, 44 sets, inline, held in a state and held in one of 1101 initial
states, at one worker and with every state spilled; 95bf3d3 gives another verdict in 304, this branch
in none but 10 (filters held in a state, where TLC searches the sorted elements and fails comparing a
record with a tuple, or orders a typed model value before a set; 0.4.1 differs the same way). The
grid's TLC verdicts were taken on an E2B copy, every held cell the same held in a state and in one
of 1101 initial states.

`test/replay-fuzz.mjs` has two more families. Effects: an ALIAS that prints and runs a command, and
a command or a file write in a constant, an action split, a symmetry set, an ASSUME, a temporal
property or its bound, or a step, with side.log and side.csv compared after every run. Workers that
disagree: a level-reading filter definition the initial predicate uses, and z' = y across an interval
and its elements under a temporal property. Standard error is kept after standard output, and every
output must be coherent (`incoherent`: no initial states announced or finished twice, no initial state
violated after they finished, no pass beside an error, the counts after the temporal checking those
of the progress line before it). The workers categories follow the rule above. On 95bf3d3, 3,000
specifications of seed 71 (E2B copy): 268 differences, each an ALIAS evaluated twice (104), an effect
repeated (60) or an incoherent output (125: initial states announced twice 77, an initial state
violated after they finished 77, counts after the temporal checking 48, the temporal checking never
finished 30).

The final build, seeds 72 and 73, 10,000 specifications each, on E2B copies: 0 differences in 20,000.
Counted apart: 257 where a command ran and the behaviour is not printed (0.4.1's verdict, counts and
files, each effect once); 503 passes with workers as 0.4.1 with 3 workers prints them; 181 violations
with workers whose report is one worker's after the search's own lines; 1,257 with workers where one
worker finds another result and the search's verdict is printed without the behaviour, as 0.4.1 with 3
workers finds it; 35 level-reading definitions and 5 step-cache specifications with workers, printed by
the rule; 866 with TLC's verdict and counts where 0.4.1 differs, 288 with an error where TLC fails at
another step, 2 with an error where TLC fails comparing other values first; and 2 with 0.4.1's error
at the same step but for the order of a union with one explicit side (a VIEW hides it from TLC's
fingerprint, and everystate, as 0.4.1, sorts the union's elements and fails where TLC enumerates it).
A first run of those seeds left 11 such differences uncounted, which gave the last three categories.

The whole outputs, apart from times and progress lines, on E2B copies of the final build, against
0.4.1 at one worker: the 134 violating Minds rows at one worker, `-frontier-mb 0`, `-workers 4` and
`-workers 4 -frontier-mb 0`, 536 of 536; the 23 passing rows the same four ways (against 0.4.1 with 4
workers in the worker modes), 92 of 92; TLC's test-model directory of the tlaplus checkout at hand (282
specification and configuration pairs), 280 identical in each of the four ways, the other two timing
out at 60 s on both sides. `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27,
replay 70 of 70, membership 2832 of 2832. Nothing here touches the search loop but for the removal of
the limits it polled, so the round-4 measurements stand.

## How to reproduce

```sh
cargo build --profile profiling --features memstats --target-dir target-mem
EVERYSTATE_MEM_STATS=1 target-mem/profiling/everystate -frontier-mb 2048 -workers 4 -config M.cfg M.tla
EVERYSTATE_PAR_DEBUG=1 everystate -frontier-mb 0 -workers 4 ...   # the summary line counts spilled bytes
RS=base/everystate RS2=new/everystate node scripts/bench.mjs --skip tlc,wasm,node,bun   # two builds, back to back
node test/replay.mjs --bin target/release/everystate   # traces of dropped states against 0.4.1's
node test/replay.mjs --update --bin <0.4.1 binary>     # rewrite the expected outputs (0.4.1 rejects -frontier-mb)
node test/replay.mjs --update --bin <0.4.1 binary> --case NewCase   # write one
node test/replay-fuzz.mjs --base <0.4.1 binary> --bin target/release/everystate --n 12500 --seed 41 --jobs 8 --tlc <tlc>
node test/replay-fuzz.mjs --base <0.4.1 binary> --seed 41 --from 6291 --n 1 --keep dir   # F41006414 again
node test/replay.mjs --update --mode mb0 --ext dropped.out --bin <this build> --case NewCase   # one mode's output
node test/membership.mjs --bin target/release/everystate   # membership against TLC's recorded verdicts
EVERYSTATE_TRACE_TIMEOUT=0 everystate M.tla   # a violation of dropped states without its new search
EVERYSTATE_TRACE_MB=1 everystate M.tla        # ... the new search out of memory
```

`<tlc>` is a command that takes TLC's arguments, such as `java -cp tla2tools.jar tlc2.TLC -workers 1`.

## Release minds-0.4.1.1

`release/minds-1` merges `fix/except-key-type` (which holds `fix/tlc-parity`) and then this branch
onto 875466d. The one conflict in code was membership in `src/value.rs` (sets of records, tuples and
sequences, and intervals). It keeps this branch's reading of a string as the tuple of its characters
and except-key-type's rule that a value TLC converts to no record or tuple fails. That rule also
covers a function over Nat, Int or STRING, where this branch had answered FALSE; TLC 1.7.4 fails on
all six such cells. Test data moved with it: four parity cells left `esRejects` (a string in
`{1} \X {2}` or Seq({1}) now answers as TLC does). A record in a filter held in a state now fails as
TLC's does, from except-key-type's record comparison; `("a" :> 1)` there fails where TLC answers
FALSE, because everystate holds it as that record. That is a refusal, listed in membership.tsv.

The merge's checks, on E2B copies against 0.4.1 at one worker:

- `npm test`: 47 of 47 (with the parity grid's 35,346 cells), community 21 of 21, workers 27 of 27,
  replay 70 of 70, membership 2832 of 2832.
- `test/replay-fuzz.mjs`, seeds 81 and 82, 6,000 specifications each: 0 different.
- Minds rows in the four ways: 134 violating rows 536 of 536, 30 passing rows 120 of 120,
  send-once's four largest violating rows 16 of 16.
- tlaplus/Examples (149 models up to 30 s): 149 of 149 in each of the four ways.
- TLC's test-model directory (423 configurations, 60 s): 416 or 417 identical. The rest are timeouts
  (Github710b, and Calculator at `-frontier-mb 0`, 55 to 58 s on this branch alone too) and
  EmptySetEqAssume, a model for TLC 1.8 (it imports TLCExt). There, everystate now fails on
  `{<<>>} = [{} -> Nat]` as TLC 1.7.4 does, where 0.4.1 answered FALSE; except-key-type alone does
  the same.

## Upstream sync, steps 1 to 3 (branch sync/upstream)

The fork moves onto upstream's search on value ids (mattzcarey/everystate b0fe0ff, 0.4.4) and rebuilds
release 1's guarantees on it as a stack of commits, not a merge (UPSTREAM-1-PLAN: 48 conflicting hunks in
checker.rs, par.rs, liveness.rs and cli.rs, where the state storage of both designs lives). Steps 1 to 3 are
on this branch; 4 to 6 (the memory budget and spill, the archive, the queue in the parallel search) bring
back what the sections above describe and are not here yet: this branch keeps every state, as upstream does,
and has no -frontier-mb, archive or second search.

1. Base: upstream as it is, the fork's release workflow (release-minds.yml; release.yml and version.yml
   run only on mattzcarey/everystate) and its tools in the modes upstream has (`--modes`, 1w and 3w;
   membership's spilled cells run with 3 workers instead).
2. Parity, three commits:
   - Upstream hashed every successor of a state before checking the first (`id_fingerprints`), so a lazy
     set among them was enumerated early: a filter printed, ran a command, set a register, read the level
     or the counts, or a huge SUBSET was built, past a violation. perf/speed-1's prefetch cases caught it
     (10 of 11 failed on b0fe0ff). `value::word_ahead` hashes ahead only what evaluates nothing; the rest is
     fingerprinted in its turn, at the parent's level and after it is counted, as 0.4.1 and TLC do.
   - Release 1's value.rs, eval.rs, compile.rs and parser.rs diff from 0.4.1 applies with no conflict. The
     step cache reads locations through SetV::contains and compare (an error is no match) and stores only
     successful evaluations, so it cannot answer where the evaluation now fails: the grids give the same
     counts with EVERYSTATE_STEP_CACHE=always and off.
   - Printing: TLC prints SUBSET S as its elements when S has fewer than 7, and a set of functions,
     records or tuples of fewer than 2000 elements; a larger one as written; an empty interval as {}; and
     fails ToString, Print and PrintT on a set it cannot count or enumerate (SUBSET Nat, [a : Nat],
     Nat \cup {1}, a filter of Nat), printing it as written in a behaviour or a message. Measured with
     TLC 1.7.4 on every kind (the probe table is in the fork PR). A print counts a set's parts in the
     order 0.4.1 printed them, so a filter among them runs where printing it always ran, and enumerates
     nothing past TLC's bound (PrintHugeSet, in 3 GB of address space).
   Later: upstream's flat workers fingerprinted a successor at its own level, as 0.4.1's workers did, so a
   filter reading the level gave them another verdict than one worker and TLC with the step cache off;
   they now fingerprint at the parent's level (f7aeae5).
3. Seams: -no-trace (as perf/speed-1, on upstream's report, with its finite temporal counterexample and
   the deadlock that completes one), and `host::Watched` from build_model on, with the clock noted, for
   the steps that drop states to read (a unit test pins it; nothing reads it yet).

Gates, on E2B copies (8 vCPU), at f7aeae5/d4d4050:
- Step 1 (ef8957a): npm test 0 (node 123 of 123, community 21 of 21, workers 27 of 27); cargo test --release
  5 of 5.
- Step 2: every grid at 0 different and 0 unsound against TLC 1.7.4, the same with EVERYSTATE_STEP_CACHE as is,
  always and off: values 18,915 same and 1,119 refusals; except-key-type 14,377 and 935; precedence 2,159 of
  2,159; grouping 7 of 7; whole models 11 and 7; PrecUnion passes; membership 2,826 and 6 (2,832 of 2,832 as
  recorded, at one worker and with 3 workers). Upstream had 978, 3,083 and 823 unsound cells there. The 19
  wrong-verdict and 6 workers-only specifications of phase 1 are replay cases at TLC's verdict
  (test/replay-tlc.mjs: verdict, counts, every behaviour state and every printed line as TLC's, the same with 3
  workers). The printing probe: this build prints as TLC on 56 of 62 kinds, 0.4.1 and upstream on 25 (the
  other 6: the empty function, and five states holding Nat, Int, STRING or Seq(S), which both refuse but
  everystate's error behaviour shows).
- replay-fuzz --tlc, seeds 201, 202, 203, 204, 5,000 each, 1 and 3 workers, against 0.4.1: 129 not explained by
  its rules. With TLC 1.7.4 run on each (TLC without ALIAS, which 1.7.4 does not have): every one prints lazy
  sets as TLC does where 0.4.1 did not; 125 have 0.4.1's verdict and counts in both modes. By cause: 76
  TLCSet("exit", TRUE) (TLC stops before checking that step's successor and reports no error; everystate, as
  0.4.1, reports its violation; three of them reach that step only now that ToString of a SUBSET and of the
  same set written out agree, as in TLC), 31 extend IOUtils (not in TLC 1.7.4), 11 TLC's verdict with other
  counts, 8 a level-reading filter in an action property, 2 refusals, 1 the level-reading definition race.
- Step 3: test/replay.mjs, 110 cases in 1w, 3w, 1w-notrace and 3w-notrace, with the step cache as is, always
  and off; npm test 0 (node 128 of 128); cargo test --release 6 of 6. release-minds.yml, dispatched on the
  branch, builds and smoke-tests the four platforms.
- The Minds corpus (3,428 rows at monorepo main f0ef76dea48, as phase 1 ran it: 20 E2B copies, 0.4.1, upstream
  b0fe0ff and this branch at fad2d89 alternating per row, 600 s at 4 workers, 900 s at one, killed past 14 GB;
  f7aeae5 changes only how a level-reading filter is fingerprinted by the workers, which no Minds row has):
  no wrong verdict in any build. At 4 workers 0.4.1, upstream and this branch answer 3,277, 3,302 and 3,355
  rows (the 53 more are connector-frames, which only this branch parses; out of memory 61, 38, 38; timeouts
  37, 35, 35); at one worker 3,178, 3,196 and 3,248 of the rows each ran. Every passing row has the same
  counts in all three; every violating row this branch's and upstream's (56 differ from 0.4.1: upstream's
  temporal checks during the search). Time on the rows all three answer, sum of medians: at 4 workers
  26,090 / 22,273 / 22,187 s (this branch 0.85x 0.4.1, 1.00x upstream; passing 0.90x and 1.00x, violating
  0.54x and 0.99x); at one worker 12,332 / 10,671 / 10,587 s (0.86x, 0.99x). Peak RSS against upstream: median
  1.00 at 4 workers (0.96 to 1.02) and at one (0.90 to 1.11). No row is slower than upstream by more than 10%
  at 4 workers; at one worker one was in single runs (invite-nudge abandon_releases, 1.18x), and five runs
  each put it at 1.03x (10.92 against 10.64 s, both with one run near 12.5 s).

What upstream's own new paths do with effects (checked, pinned by LivenessPeriodicEffects and
SafetyShapedEffects): the temporal checks during the search (-lncheck default, first at 65,536 expanded
states) evaluate each predicate once a state and each fairness step once, as 0.4.1 does at the end, but at
the check that first needs it, so what they print comes between what the search prints. A safety-shaped
property's finite counterexample stops the search (TLC 2026's behaviour: TLC 1.7.4 has no such stop and
reports a liveness violation, exit 13, at a wall-clock check); its tableau nodes evaluate their predicates
on each state paired with them, so a predicate can run twice at a state, as TLC's search pairs them. A step
written as a change (S \cup {e}) is never recorded for the step cache when it has an effect, so its fallback
to a full evaluation repeats none.

Known differences from TLC 1.7.4 left as they were (in 0.4.1, release 1 and upstream alike):
- the empty function: TLC prints `[x \in {} |-> e]` and the elements of `[{} -> S]` as `<< >>`, the
  empty tuple as `<<>>`; everystate holds both as the empty tuple and prints `<<>>`;
- PrintT and Print of a long value: TLC pretty-prints it over several lines, everystate on one;
- replay cases whose expected outputs are 0.4.1's and where TLC errors or gives another verdict
  (test/replay-tlc.mjs lists them): TLCGet("generated") is undefined in TLC 1.7.4; ALIAS is not a 1.7.4
  configuration key; TLC fails on numbers past 2^31 (`TLC can't handle a number this big`); a CONSTRAINT or
  an Init that is FALSE with a temporal property is an error in TLC; four cases do not parse in TLC
  1.7.4's SANY; PrefetchDefinitionLevel (TLC: violated) and StopRequestRerun (TLC: no error).
- a state holding a set of more than 1,000,000 elements is an error in TLC ("Attempted to construct a set
  with too many elements"), which everystate fingerprints and answers on;
- TLCSet("exit", TRUE): TLC counts the successor of the step that set it, checks no invariant on it and stops
  with no error; everystate checks it (a violation where TLC reports none);
- a set filter reading TLCGet("level") is evaluated at the level where it is enumerated; TLC's reads the level
  of the state that made it (an action property, a VIEW), and a constant definition holding one is cached per
  thread at the level where the thread first evaluates it (TLC evaluates constants once at the start).

## Upstream sync, review round 1

The review of the sync at ef6e0d8 (fork PR #2) proved three faults, one of them upstream's (93212bf), and
two gaps that 0.4.1 and upstream have too. Each fix is a commit of its own, so the steps stacked on this
branch rebase onto them one at a time.

- A print's errors (0b34eb8). 08e2500 noted a print's first error in a thread-local flag, which a ToString
  or PrintT that a set filter ran during the print cleared, so the print answered where TLC, 0.4.1 and
  upstream fail; after a failed count it fell back to the written form by evaluating the parts again (a
  filter's PrintT or IOExec ran twice), and went on past a fatal error. The formatter returns a Result:
  ToString, Print and PrintT fail at the first error and evaluate nothing after it; a behaviour, -json, an
  ALIAS, a dot graph or a message print the set as written, and a filter whose enumeration or membership
  test failed (`FilterSet::failed`) is printed as written there, not evaluated again.
- A print's counts (aae5313). 08e2500 counted products with saturating arithmetic: (SUBSET (1..25)) \X {}
  came to 0 and [SUBSET (1..25) -> {1}] to 1, and the print enumerated them through elems(), which built the
  huge factor before it met the empty one. A print now counts a set as TLC's Value.size() does, from its
  parts in the order written, never by enumerating SUBSET, a product or a set of functions: SUBSET of 31
  elements or more, and a product or set of functions inside another whose count passes an int, are TLC's
  overflow error; at the top of the print, a product whose running count passes an int prints as written
  (TLC's toString stops multiplying there: (1..100000 \X 1..100000 \X {}), where 08e2500 printed {}). A
  set counted empty prints as {} (SUBSET of one as {{}}, the functions on an empty domain as the empty
  function) with nothing enumerated. Printing a set of functions as its elements builds its domain: past
  1,000,000 elements it prints as written in a behaviour and fails ToString, where TLC 1.7.4 runs out of 2 GB
  of heap (it then prints no behaviour at all). And elems() of a product, a record set or a set of functions
  answers from a factor known to be empty without enumerating the others, where every factor before it is
  quiet (enumerating it can neither fail nor evaluate the specification), as TLC's enumerator stops at the
  first factor with no element (taken back in review round 2: it answered where TLC fails). Probed with TLC
  1.7.4 on 90 shapes (empty, singleton, huge and overflowing
  factors, before and after each other, with filters and Nat): each as TLC prints it, but for the empty
  function (TLC's << >>) and the sets of functions on 2^25 sets or more, where TLC runs out of memory.
- Settle (b17eafc). Upstream's settle enumerated SUBSET, a product, a record set or a set of functions
  whenever a filter was a part of it, which hung or failed as too large under a VIEW that leaves the variable
  out (TLC and 0.4.1 pass). Only the filters are enumerated now, and the set around them is rebuilt around
  their elements; a union, intersection, difference or UNION with a filter in it is still enumerated whole,
  and a set that cannot be enumerated is left as it is, as upstream does. Settle still evaluates a filter's
  predicate when the value is assigned, where TLC waits until something reads it (upstream's design, kept).
- The step cache's memberships (a13f35a). `e \in var` and BagIn(e, var) recorded the same location and
  member_of answered it for a set, a function, a tuple or a record alike, so 1 \in {1, 2} cached answered
  for x = <<10, 20>>, whose \in fails. A location is now In or BagIn, found only in a value of its
  operation's kind, by the test the operation itself makes.
- Prints are effects (18ba4ce): `Watched::print` notes Print, PrintT and AssertEq on the main thread as
  order-dependent and unrepeatable, as a command is, for step 4's second search.
- Follow-ups taken: a step the step cache records as a change settles what it puts in, and settle reaches a
  function's keys, a bag's elements (8c525c4, which settled what a change takes out too until round 2; with the
  cache on, a filter put in by EXCEPT, \cup or (+) read a blank next state); a successor whose fingerprint at
  the parent's level fails is reported, not fingerprinted again at the next level (where a level-reading filter
  could pass and every effect ran twice), and a search that is not flat (a CONSTRAINT, an action constraint or
  property, a VIEW, a SYMMETRY) fingerprints its successors at the parent's level too, as the flat search, the
  workers and TLC do (1a84482; its second half, the parent's level for a search that is not flat, is
  reverted in round 2).
- Left: upstream's temporal checks during the search evaluate a passing safety-shaped property's predicates
  there and again in the final check (each as often as TLC's tableau pairs them, but a third time for an
  effect); BagIn of a function whose values are not counts answers where TLC fails; settle evaluates a
  filter when it is assigned.

Tests: 41 replay cases (PrintError*, PrintEmptyHuge*, PrintSingletonHuge*, PrintCountOverflow*,
PrintSeqEmptyHugeInMessage, EnumerateEmptyHugeProduct, Settle*, StepCache*, FingerprintError*,
ConstraintFingerprintLevel), each failing on ef6e0d8 (but SettleFilterInProduct, which pins upstream's #3
for a factor; the StepCacheMember* cases with the cache on or always) and passing in 1w, 3w, 1w-notrace and 3w-notrace with
the step cache as is, always and off, and each TLC's verdict, counts and printed lines by
test/replay-tlc.mjs where TLC 1.7.4 can run it; a step cache test (always against off and the tree-walker);
the host's unit test. test/replay-fuzz.mjs has four new families (printEmpty, printError, settleView,
memberKind) with two oracles beside 0.4.1 (a difference in the printing families is TLC's only where what
the specification printed is TLC's too; memberKind must give one output with the step cache as is, off and
always), and three causes the last rounds sorted by hand are rules: 0.4.1's output but for printed values,
the precedence conflict SANY reports in a specification TLC cannot run, a level-reading filter.

Gates, on E2B copies (8 vCPU), at f5cd252:
- npm test's suites with EVERYSTATE_STEP_CACHE as is, always and off: node 129 of 129, community 21 of 21,
  workers 27 of 27, replay 151 of 151, membership 2,832 of 2,832; cargo test 6 of 6 (here).
- The grids against TLC 1.7.4's recorded verdicts, in each of the three cache settings: values 18,915 same
  and 1,119 refusals, except-key-type 14,377 and 935, precedence 2,159 of 2,159, grouping 7 of 7, whole
  models 11 and 7, PrecUnion passes, membership 2,826 and 6; 0 different and 0 unsound everywhere.
- replay-fuzz --tlc, seeds 601 and 602, 5,000 each, 1 and 3 workers, against 0.4.1: 0 different (601: 2,937
  identical, 1,705 TLC's verdict and counts where 0.4.1 differs, 92 an error where TLC fails, 138 with
  workers as 0.4.1's workers, 3 the level-reading definitions' race, 80 0.4.1's but for printed values, 43
  the precedence conflict SANY reports, 1 a level-reading filter, 1 that 0.4.1 timed out on; 602: 2,897,
  1,733, 84, 157, 4, 77, 48). At cbb2c05, before the three rules, the same seeds gave 130 and 127
  differences: 124 extend IOUtils and are 0.4.1's but for printed values, 91 are that precedence
  conflict (SANY 1.7.4 reports it on each, read with its commands as constants), 29 set TLCSet("exit",
  TRUE) and are 0.4.1's but for printed values, 9 have a level-reading filter, and 4 are 0.4.1's verdict
  and counts, TLC's verdict and distinct states with more generated states in TLC's count (3), or a
  refusal where everystate, as 0.4.1, sorts a union of sets and tuples TLC only enumerates (1). The old
  rules had counted many of the IOUtils ones as errors where TLC fails, from TLC's own parse error.
- The new families alone, seed 501, 80 specifications: ef6e0d8 differs on 25 (settleView 10, printEmpty 6,
  printError 5, memberKind 4 by the cache oracle), this branch on none. Seed 603, 2,000 of
  them at 1 and 3 workers with --tlc: ef6e0d8 differs on 560 (settleView 293, memberKind 183 by the cache
  oracle, printEmpty 47, printError 37), this branch on none (1,022 as 0.4.1, 918 TLC's verdict and counts,
  60 an error where TLC fails).
- The Minds corpus (the 3,428 rows at monorepo main f0ef76dea48, as before; 20 E2B copies, one run each of
  0.4.1 and this branch at 4 workers, 600 s, killed past 14 GB): no wrong verdict in either. This branch
  answers 3,356 rows and 0.4.1 3,275 (53 more are connector-frames, which only the sync parses; 28 more 0.4.1
  ran out of memory or time on); every row both answer has the same verdict, with 0.4.1's counts on all but
  56 violating rows (upstream's temporal checks during the search, as at ef6e0d8). Against ef6e0d8, from a
  run of 0.4.1, ef6e0d8 and cbb2c05 in 19 other copies (3,257 rows): the same verdict and counts on all 3,190
  rows both answer; person-join/same_split passed here in 484 s and timed out at 600 s for both of those in
  their copy. Time was not compared: no search path changed but a scan of a product's factors when one is
  enumerated and a level set around one fingerprint.

## Upstream sync, review round 2

The second review (of ff01563) proved that four of round 1's fixes decided an answer without the evaluation
TLC makes, and a fifth refused a print TLC makes. The rule this round: evaluate what TLC 1.7.4 evaluates, in
its order, read from its code (tla2tools v1.7.4: SetOfTuplesValue, SetOfRcdsValue, SetOfFcnsValue,
SubsetValue, SetPredValue, the set operators' toString and size(), FiniteSets.Cardinality) and probed with
TLC; where that order cannot be shown, no shortcut. Each fix is a commit of its own.

- Delta settle (0650d6f). 8c525c4 settled what a change recorded for the step cache takes out (\, (-)) as
  well as what it puts in, so x' = x \ {{a \in SUBSET (1..20) : x = {}}} built a million sets with the cache
  on where TLC and the cache off compare nothing. Only what goes into the next state is settled.
- The level (311face reverts 1a84482; a88a6d4 brings back its first half). Fingerprinting the successors of a
  search that is not flat at the parent's level gave a depth-2 state the initial states' level 1, so a VIEW
  reading TLCGet("level") merged them with one worker and missed violations 3 workers, TLC and 0.4.1 find. The
  reported fingerprint error stands alone: it changes only the flat search, where every successor is in the
  model and nothing is evaluated between its two points. The level gap it meant to close (a CONSTRAINT's
  successor fingerprinted one level later than in the flat search) is left as 0.4.1 has it.
- Enumeration (438f4a1 takes out the shortcut; 06d1c32 and 532d6ae follow TLC's enumerators). aae5313 answered
  from an empty factor without enumerating the factors before it, so Nat \X {} and friends, a failing or
  effectful filter beside an empty factor, and [SUBSET (1..31) -> {}] answered where TLC fails. Now: a product
  or record set takes each factor's first element in turn and stops at one with none (`SetV::has_first`, exact
  for intervals, SUBSET, products and sets of functions, the whole enumeration for any other set, which
  evaluates all TLC does and more); SUBSET S counts S first (TLC's size(), with its overflow) and gives {{}}
  for an empty S; [D -> R] enumerates D, then R only if D has an element, and asks of R on an empty D only
  that it be an enumerable kind (TLC's `instanceof Enumerable`: not Nat, Int, Real, STRING, Seq or Any). On 15
  order probes the branch gives TLC's verdict on all 15 and its printed lines on 13 (ef6e0d8: 7 and 3); the
  two left are effect counts (a filter before an empty factor prints once per element where TLC stops at its
  first; TLC takes a range's first element again for each domain element).
- Cardinality (e7139a5). It counted with saturating arithmetic, so a product with an empty factor beside
  SUBSET (1..31), Nat or a count past an int answered 0 where TLC's size() fails (8 of 14 probed shapes; 0.4.1
  too). It counts through `value::tlc_size` now (the count a print and SUBSET's enumerator make), its errors
  wrapped as TLC wraps an overridden operator's.
- Print width (2e35a36). `wide_domain` refused a print whenever any set of functions in it had a domain past
  1,000,000 elements; it now walks only the domains the enumeration builds, in its order.
- Print effects (859077e). Printing SUBSET, \cup, \cap, \ or UNION around a filter that failed counted the
  set again and so ran the filter's PrintT or command once per level (and again after its fingerprint failed).
  `holds_failed` sees a failed filter through any set around it; a shown print (behaviour, -json, ALIAS, dot
  graph, message) prints such a set as written and evaluates nothing of it twice. ToString, Print and PrintT
  are unchanged (they stop at the first error and evaluate as TLC does). TLC's own print repeats such an
  effect 3 or 4 times; here it runs once.

Known and left (each in ef6e0d8 too, found by the fuzzer and sorted by hand, see the gates):
- equality or comparison with a set this build cannot enumerate by its parts ({} = [({} \X Nat) -> {1}]) is
  refused where TLC enumerates it in its order and answers (release 1's rule; a refusal, never an answer);
- TLCSet("exit", TRUE): TLC stops at that step with no error, everystate checks the successor's invariant (a
  violation where TLC reports none), now met more often because ToString of a lazy set and of its elements
  agree, as in TLC; the empty function still prints <<>> where TLC prints << >>;
- a union, intersection or difference holding a failing filter fails when it is assigned (upstream's settle),
  one step before TLC's fingerprint, and an ALIAS holding one shows upstream's _ALIASEvalError;
- upstream's temporal checks during the search stop at another count than 0.4.1 on violating specifications;
- a filter before an empty factor is enumerated whole where TLC takes its first element (its effect runs once
  per element, TLC's once), as in ef6e0d8 and 0.4.1.

Tests: 42 new replay cases (192 in all: StepCacheDelta*Removal, ViewLevel*, EmptyFactor*, EnumerateInTlcOrder,
EnumerateSubsetCountOverflow, EnumerateEmptyDomain*, Cardinality*, PrintEmptyDomainHugeRange*,
PrintSubsetEmptyHugeFunctions*, PrintFailedFilterIn*, PrintFingerprintFailedFilter*), each failing on ff01563
and passing in 1w, 3w, 1w-notrace and 3w-notrace with the step cache on, always and off; FingerprintError*
kept with the reported error alone; ConstraintFingerprintLevel left with the level change.
test/replay-fuzz.mjs has four families (emptyFactor, levelView, deltaRemoval, printFailed), an address-space
limit per specification, an oracle that a failed filter's effect runs once, a refusal rule, a TLC copy of a
specification that runs commands, and --prior for differences the build before the round has too.

Gates, on E2B copies (8 vCPU) with the release build at 8b80132 (src as at 7e2bb0b):
- npm test's suites with EVERYSTATE_STEP_CACHE as is, always and off: node 129 of 129, community 21 of 21,
  workers 27 of 27, replay 192 of 192, membership 2,832 of 2,832; cargo test 6 of 6 (here).
- The grids against TLC 1.7.4's recorded verdicts, in each cache setting, as round 1: values 18,915 same and
  1,119 refusals, except-key-type 14,377 and 935, precedence 2,159 of 2,159, grouping 7 of 7, whole models 11
  and 7, PrecUnion passes, membership 2,826 and 6; 0 different and 0 unsound everywhere.
- replay-tlc on all 192 cases: the new ones are TLC's but for TLC's 0-based level in a VIEW (ViewLevel*), the
  << >> of the empty function, no behaviour after TLC's unexpected exception (FingerprintError*,
  PrintFingerprintFailedFilter) and TLC's print running a failed filter 3 or 4 times (PrintFailedFilterIn*).
- The four new families, seed 810, 400 specifications at 1 and 3 workers with --tlc and --prior ef6e0d8:
  ff01563 differs on 125 (69 a failed filter's effect run 2 to 9 times, 29 the step cache's output against the
  cache off, 8 the workers' verdict against one worker's, 19 another verdict or output); this branch on none
  (73 TLC's verdict and counts, 73 each effect once, 2 refusals).
- replay-fuzz --tlc --prior ef6e0d8, seeds 811, 812, 813 and 814, 2,500 each (10,000), every family, 1 and 3
  workers: 0 different. 5,875 identical, 3,011 TLC's verdict and counts where 0.4.1 differs, 495 each effect
  of a failed filter once, 260 workers as 0.4.1's workers or a level-reading definition's race, 143 an error
  where TLC fails, 96 0.4.1's but for printed values, 55 the precedence conflict SANY reports, 38 0.4.1 timed
  out; 24 refusals (23 release 1's refused equality with a set it cannot enumerate by its parts, 1 a function
  compared with a set; ef6e0d8 prints the same on each) and 3 that ef6e0d8 prints too (TLCSet("exit", TRUE): a
  violation after the exit TLC does not report). A first run lost 7 of TLC's verdicts to parallel TLCs
  unpacking their modules into one /tmp (the copy's wrapper now gives each its own java.io.tmpdir).
- The Minds corpus (the 3,428 rows at monorepo main f0ef76dea48, as before; 20 E2B copies, one run each of 0.4.1
  and this branch at 4 workers, 600 s, killed past 14 GB): no wrong verdict in either. This branch answers 3,356
  rows and 0.4.1 3,277 (53 more are connector-frames, which only the sync parses; 26 more 0.4.1 ran out of
  memory or time on); every row both answer has the same verdict, every passing row the same counts, and 56
  violating rows other counts, all temporal properties (upstream's checks during the search, as in round 1).
  Time was not a gate (single runs: 22,036 s against 0.4.1's 26,028 on the rows both answer).

## Upstream sync, steps 4 to 6, and the catch-up (branch sync/upstream-2)

Steps 4 to 6 of UPSTREAM-1-PLAN on top of steps 1 to 3, the whole stack rebased first onto upstream `main` e019e61
(0.4.5), so that every gate ran once, on the final base. Release 1's bounded memory and release 2's archive are back,
written on upstream's search on value ids; every state the search found is still printable from the states
themselves, never from a replay.

The heads measured before each rebuild, which the sections below cite (6ad469e, 1e82892, 67a3f3d, 16739cd), are
kept on the fork as `archive/sync-upstream-2-g1` and `archive/sync-upstream-2-g4`.

### The catch-up (e019e61)

Upstream added since b0fe0ff: 0adb04e (filters whose predicate reads the state through a LET, an argument or an
instance are no longer taken for constants; an initial state is checked as soon as it is found, with workers too
when Init or a check may have an effect; TLCDefer; a set of records, tuples or functions of more than 50 million
elements fails before it is built; config scopes; SANY; variable order), 1a4bad0 (SVG operators, gzip in
IOSerialize, finite k-subsets, CounterExample of a clean run, -noTE), da85581 (an opt-in SQLite state store,
`-store sqlite:FILE`, behind a cargo feature our release does not enable, and the serialization moved from par.rs
to codec.rs), and a WebAssembly rebuild, the 0.4.5 version and the Homebrew formula. The rebase conflicted in three
places, each kept both sides (value.rs: `enum_size` beside `known_elems`; cli.rs and README: `-store` beside
`-no-trace`); the wasm commit was dropped and rebuilt at the end. What it changed in our tests: one replay case,
WorkersInitLevelDefinition, whose workers now report the initial state one worker reports (TLC's verdict), since
0adb04e checks initial states as they are found when a check reads the level; its 3-worker outputs went.
Nothing else in replay, membership, the grids or the fuzzer moved.

Upstream `main` moved on after this rebuild, to d29a5f4 (0.4.6): release archives with an executable binary
(894fd5a), SANY's precedence conflicts reported (afd0b10), a wasm rebuild, and 47446a9 (#79), which releases a
state once it is expanded and finds a counterexample's states again by taking its steps. That is step 4 done
another way, against this fork's rule that a behaviour comes from the states the search found; this branch's
archive does what #79's replay does. Taking it is a merge of two designs of the same code (checker.rs, par.rs,
compile.rs), left as the next step rather than folded in after every gate here had run.

### PR #2's review fixes (f5cd252, a829dbc, then 88d658d)

sync/upstream gained ten commits from PR #2's first review round (0b34eb8 to f5cd252: a print error stops the
print, a printed set counted as TLC counts it, settled filters, the step cache's membership locations, an
effect noted for a line printed on the main thread, a successor whose fingerprint fails reported) and fifteen
from its second (ff01563 to a829dbc: a product, SUBSET and a set of functions enumerated in TLC's order and
from nothing but evaluation, Cardinality as TLC's size(), a failed filter printed as written, the
fingerprint-level part of 1a84482 reverted). The stack was rebuilt on each in turn: their code and test
commits on top of steps 1 to 3 (their wasm commits rebuilt at the end), then steps 4 to 6. The third round's
first fix (88d658d: an interval past an int fails to count, as TLC's IntervalValue.size() does) came after the
gates had run and is applied on top, with its gates run again. What met on the new base:

- Round 2 enumerates a product's factors one first element at a time and a set of functions' domain first,
  where upstream 0.4.5 sized every part before building (`enum_size`), evaluating parts TLC never reaches
  (`{} \X Nat` failed). The rebuild takes round 2's order and keeps upstream's guard against building more
  than 50,000,000 elements, from the parts already enumerated (fb5bd24 restores it for a set of functions,
  dropped outside the conflict: `\E f \in [1..40 -> BOOLEAN] : TRUE` otherwise asked for 17.6 TB).
- Cardinality: round 2's count through `tlc_size` (TLC's size()), not upstream's shortcut for an empty
  product, which answers where TLC fails.

- aae5313 made `count` fail with TLC's overflow error once a product passes an int, and the set bound read
  it, so [1..40 -> BOOLEAN] or (1..100000) \X (1..100000) held in a state slipped past the bound (to
  upstream's 50,000,000-element error, or a hang). TLC 1.7.4 refuses them as too many elements (probed); the
  bound now reads `SetV::size()`, which saturates.
- 38 of the review's replay cases (17 of round 1, 21 of round 2) fail to evaluate an assumption. b0fe0ff
  exits 255 there; upstream 0.4.5 exits 10, as TLC 1.7.4 does, so their outputs carry exit 10 here and differ
  from PR #2's in that line only.
- 18ba4ce notes a line printed on the main thread as an effect: order-dependent, which keeps every state
  (`release`), and unrepeatable, which refuses the new search. ChangedJson's `ASSUME PrintT` now keeps every
  state, so its behaviour is printed from them with no archive too (its dropped output went). No Minds
  specification prints or runs an effect. A print changes no value a later step reads, so it could make the
  run unrepeatable only and keep the memory bounded: a follow-up for the review's semantics, not changed here.
- With prints unrepeatable, the archive giving up on a state it cannot serialize (a lazy set with a
  predicate it holds, which two disjuncts assigning the same filter leave in the first successor) left 20
  replay-fuzz specifications without a behaviour at -frontier-mb 0. The archive now keeps such a state as it
  is (`HELD`), and those 20 print what one worker prints.

### Step 4: memory

- **The window.** `Checker::states` is a window over ids `base ..` (a VecDeque); a state leaves once it is expanded
  (`release`), unless every state is kept (a recorded graph, a state store, an order-dependent evaluation,
  `KEEP_ALL`) or the states held take less than a sixteenth of the budget (at most 256 MB: a small search keeps
  everything and prints from it). The level of a state comes from the first id of each level (`level_start`), the
  outdegrees from a histogram: a visited state costs its fingerprint-set slot, parent and action.
- **The queue.** release 1's `queue.rs` (batches of consecutive states, spilled to unlinked temporary files past
  `-frontier-mb`, a quarter of the available memory by default, read back in order), with u32 offsets and batches
  shrunk when closed. The search on value ids holds each state as its row of ids there (4 bytes a variable), so a
  frontier spills as rows; values that cannot be interned are kept beside it (`IdStore`) until their state leaves.
  The search on values holds a state as a value, serialized in the queue once those held would pass the budget
  (`hold`).
- **The value table.** Measured first, on the largest rows at one worker with every state kept (cargo feature
  `memstats`, `EVERYSTATE_MEM_STATS=1`, E2B copies; out/m1 to m4): it is at most 14.7 MB, under 1 byte per state —
  connector-leader holder_account_lease 0.3 MB (2,038 values) at 36.4M states, invited-friend split_kept 14.7 MB at
  16.9M, post_withholds_ack 2.6 MB at 15.5M, keyword_row_lost and sends_off 1.8 MB at 8–11M, cross-owner owner_sends
  0.1 MB at 20.5M, and on the VIEW rows of send-once, which run on values, nothing. What took the memory was the
  states (118 to 283 bytes of ids, about 730 as values), the fingerprint set (26 to 48 bytes) and the per-state
  vectors (26 to 44): every state kept ran out of 15 GB of address space at 15 to 22 million states on six of the nine
  rows. So the table's budget is a quarter of the available memory (`EVERYSTATE_TABLE_MB`), which these rows never
  reach; it guards a model with many distinct values. Past it, at the start of a level, the table moves to a new
  epoch that holds only what the states held refer to (`Checker::compact`): in id mode every held row is renumbered
  (`hashcons::Moved` interns each value again, keeping its node), on values the held states keep their values. Every
  cache of ids starts again: the step cache (`Plans::clear_cache`) and a skeleton's constant sets, whose values are
  evaluated once and whose ids are taken again per epoch (`compile::Dom::Const`). Nothing is evaluated.
  EVERYSTATE_TABLE_MB=0 compacts at every level (a test mode).
- **The fingerprint set.** Upstream's `FpSet` (a u64 key and a u32 id a slot) grew at half full: at 36 million
  states 1,536 MB, and 2,304 MB while it grows, the largest part of the peak once the states are dropped.
  It grows at three quarters now, as release 1's does (`past_load`): connector-leader holder_account_lease at
  4 workers went from 95.0 s and 2,965 MiB to 97.7 s and 1,869 MiB, and at -frontier-mb 0 from 2,722 to
  1,511 MiB (release 1 1,448, release 2 1,508); invited-friend split_kept from 3,947 to 2,854 MiB, at
  -frontier-mb 0 from 2,932 to 1,723 (release 2 1,594), in the same time. The rest of that peak is the parent
  and action vectors (8 bytes a state) and, with workers, each worker's own table of values.
- **Liveness and -dump** keep every state, as bytes past the budget and, with workers, the workers' bytes; nothing
  rebuilds them all as values any more (upstream did, at the end and before every periodic check, which ran the
  liveness rows out of memory at 4 workers). Liveness reads a state through `state_at` and keeps what it read
  (`liveness::States`): every state decoded once, sharing with its parent the variables encoded the same, while they
  fit the budget (release 2's preload), else the states read last in a table sized by it.
- **A behaviour to a dropped state** is printed, where the archive does not hold it, by release 1's new search
  (`cli::exact_run`, `host::Gate`, `host::Capture`), with every rule of review round 5.

### Step 5: the archive

release 2's archive (perf/speed-1 be5652a, bbaf0c2, c519757, and 85a89b2's gating): once the states stop being all
kept, a state is written to an unlinked temporary file when it is released after being expanded, in id order, as
only the variables it does not share with its parent: by identity on values, by id in id mode (equal ids are one
node), whole where it is held serialized or numbered. `trace_to` reads a dropped state back from it, each a
successor of the one before, so a behaviour is the very states the search found. A state that cannot be serialized
(a lazy set with a predicate it holds) is kept in memory as it is (`HELD`) instead of giving the archive up: release 2
gave up there, and once a line printed is an effect (18ba4ce) the new search that would then print the behaviour is
refused. A state the workers numbered is archived as a DELTA too: the merge notes which numbers it shares with its
parent, numbered in the slice it expands (equal numbers are equal encodings), and only the others' encodings are
written. Archived whole, they cost 12 to 17% of a long passing row at 4 workers; as deltas, 2 to 7% (3 runs each,
medians, f5cd252 / whole / delta / delta with -no-trace): connector-leader holder_account_lease 86.0 / 99.6 / 94.2 /
87.9 s, invited-friend carrier 121.6 / 136.2 / 126.7 / 122.1 s, replied_then_kept 120.3 / 136.6 / 125.2 / 123.3 s,
at a quarter of f5cd252's memory. On inventory-reuse fenced_as_built at 3 workers the archive's work went from 568
to 181 ms and its file from 237 to 120 MB. The new search runs only when the archive gave up (`EVERYSTATE_ARCHIVE_MB`, a quarter of the available memory
by default, or a file that cannot be written). `-no-trace` archives nothing. `-frontier-mb` is back in the usage,
and test/replay.mjs, test/replay-fuzz.mjs and test/membership.mjs run their spilled modes again by default.

### Step 6: the parallel search

The workers' states go to the checker's queue as they are merged: serialized, or, in id mode, as the numbers of
their values (`hold_numbered`; `Dict` moved to the checker so that `state_at` decodes them). `Par::store` and the
whole-level frontier batch are gone; a level is searched a slice at a time (`Par::slice`: at least 1 MB or a batch
of the queue, copied whole), upstream's `level_ids` (claims and `Firsts` per slice, in slice order, so the first
occurrence of a fingerprint is still the one the sequential search meets first) or `Par::level` for a model that is
not flat, and the states expanded are released and archived after each slice. The numbers of values are bounded as
the table is: at a level boundary past the budget, the numbered states held are serialized (`Checker::renumber`)
and a new `Dict` starts; a worker forgets the numbers of another numbering (`Dict::gen`), and past its share of the
budget starts its table of values, its encodings and its step cache again between two jobs.

### A set of more than 1,000,000 elements

TLC 1.7.4 builds an enumerated set an element at a time in a `ValueVec`, whose `ensureCapacity` throws once its
capacity is at `TLCGlobals.setBound` (1,000,000), read from the jar's bytecode: building a set of more elements
fails with `Attempted to construct a set with too many elements (>1000000).`, wherever it happens. Probed on 75
specifications (Init, a step, an invariant):

| fails in TLC 1.7.4 | passes |
|---|---|
| a set comprehension of more than 1,000,000 elements, duplicates counted (`{i % 2 : i \in 1..1000001}`) | SUBSET (1..20) (1,048,576) held in a state, Cardinality, `\E`, CHOOSE, `=`, `\in`, ToString |
| a filter keeping more than 1,000,000 | Cardinality of a product of 1,001,000 |
| `\cup`, `\cap`, `\`, UNION of enumerated sets past it (`(1..1000001) \cup {0}`, `(1..1000002) \ {1}`) | an interval of 1,000,001 held; `(1..1000001) \ {1}` |
| a set of functions, records or tuples past it held in a state, or compared with another set (`=`, `\in` a set of sets) | two products with the same factors compared; `\E`, `\subseteq` over one past it |
| a function holding such a set | a function with a domain of 1,000,001 |

everystate answered on all 36 such probes. As built first (d08c6f5, 29ce74a), it counted a set of functions,
records or tuples ahead of building it, which PR #3's review blocked: the count sized a range before its domain,
multiplied past an empty factor, and enumerated filters and Nat TLC never reaches (see the next section).

The bound now applies where TLC meets it and nowhere ahead, as each element joins the set being built
(`SetV::build_count`, with `value::SET_BOUND`'s comment quoting `ValueVec.ensureCapacity`): a comprehension
(each value, duplicates too, after it is computed), a filter, `\cup`, `\cap` and `\` of an explicit set, UNION of
explicit sets (each element once, as `UnionValue.union`'s `if (!result.member(elem)) resElems.addElement(elem)`),
`\cup` of an interval past the bound whatever the other side (IntervalValue.cup adds the interval first), and
TLC's `toSetEnum` of a set of tuples, records or functions, a filter, or a lazy `\cup`, `\cap`, `\` or UNION: the
first three element by element as made, a filter by its kept elements before its predicate meets another, the
lazy unions side after side with their duplicates (SetCupValue and UnionValue add every element their
enumerator gives). TLC converts a set that way to fingerprint, compare (`equals`, `compareTo`) or count it
(`size()`, so Cardinality of a filter or lazy union), on the domain of a set of functions it enumerates
(`domain.toSetEnum()`), on the base of SUBSET (`set.toSetEnum()`), and to print a lazy set (printed as written
where that fails); `converted_elems` is each of those. The enumeration is e176b1f's, in TLC's order, unchanged:
an empty factor or domain still ends it. A set past the bound where TLC computes a state or its successors is
reported without the behaviour, as TLC reports the exception; where TLC checks an invariant or an action
property it prints the behaviour (`Checker::check_error`).

### PR #3's review: the set bound where TLC checks it (fix round 1)

PR #3's review blocked the count ahead (`converted_elems` reading `SetV::size()`), the equality fast path, UNION
and mk_set counting duplicates, and the step cache's `delta_word`, which added a 1,000,001st element without the
bound on a cache hit (B1, B3, B4). Fixes, each a commit with replay cases built from the review's repros:

- 9e8f3c1: `set_eq` follows TLC's SetOfTuplesValue, SetOfRcdsValue and SetOfFcnsValue.equals before anything
  else: emptiness first (`has_first`, each factor's first element in turn), then the parts in order, neither set
  built (E1 to E8). Followed exactly, [{} -> {1}] = [{} -> {2}] and [{1} -> {}] = [{2} -> {}] are FALSE (TLC's
  SetOfFcnsValue.equals compares domains then ranges with no test of emptiness), [a : Nat] = [a : Nat] fails
  (TLC's emptiness test enumerates Nat) and ({} \X Nat) = ({} \X Nat) is TRUE, each as TLC 1.7.4 (0.4.1,
  e176b1f and ba2df21 had the other answer). 14 cases (SetEq*).
- 7de06da: the bound at construction above, the count ahead gone. 29 cases (SetBound*), including the A, L3,
  L16, RS9, U1, U2 and U4 repros and seven probes where every earlier build answered and TLC fails (a lazy
  `\cup` with duplicates held, compared or counted; Cardinality and the domain of a set of functions of a filter
  keeping 2^20 sets; a lazy `\` or `\cap` past the bound printed as written).
- 8ace096: `delta_word` refuses an addition past the bound as `set_one` does, so the successor is built and fails.
- 198dcd3: the behaviour is dropped only where TLC drops it, and dropping it no longer marks it lost (C1, C2: no
  warning and no second search with no archive).
- ac8e548: test/replay-fuzz.mjs families `setBound`, `lazyEq` and `boundCache`, held to TLC's verdict (see its
  header).

Left as they were (e176b1f's, outside the bound): a filter factor before an empty factor is enumerated whole where
TLC takes its first element; a filter factor inside a product is enumerated once where TLC enumerates it again for
each element of the factors before it (so it prints once per element, not once per combination); `{} = ({} \X
Nat)` and other comparisons of an explicit set with a set this build calls non-enumerable refuse where TLC answers;
an action property's failed evaluation is worded as an unexpected exception, with one state left on the queue
where TLC has none; `[a : SUBSET (1..40)]` held fails with this build's "too large" message where TLC's says too
many elements; `\E f \in [1..40 -> BOOLEAN] : TRUE` meets upstream's bound of 50,000,000 where TLC iterates.
The first of these is what the fuzzer still finds where the bound stops TLC early: a filter factor of a product
enumerated whole before TLC's emptiness test or domain conversion fails, so its later elements' predicates run
(prints) where TLC's never reach them, as e176b1f's do whenever it enumerates such a product.

Gates of fix round 1 (E2B copies, 8 vCPU, the release build of 74931c9; the fuzzer as of 4ad8f0b):

- `cargo test --profile profiling`: 13 of 13. npm test exit 0: node 156 pass of 160 (4 skipped), community 22 (FiniteSetsExtTests
  blocked, as listed), workers 27 of 27, replay 253 of 253 in all ten modes, membership 2,832 of 2,832.
- Grids with EVERYSTATE_STEP_CACHE as is, always and off: values 18,915 same and 1,119 refusals, except-key-type 14,377
  and 935, precedence 2,159, grouping 7, whole models 89 and 7 of 96, membership 2,826 and 6: 0 different and 0
  unsound in each, as before. Replay 253 of 253 in all ten modes with each cache setting and with
  EVERYSTATE_TABLE_MB=0. test/replay-tlc.mjs: 177 cases as TLC (132 before; the 50 new cases are 45 as TLC, 3 that
  run commands TLC 1.7.4 cannot, SetBoundDomainBeforeRange printing the range once per element where TLC prints it per
  combination, and SetBoundActionPropertyBehaviour's queue count, which e176b1f prints too).
- The 50 new replay cases fail on ba2df21 but for SetBoundNoBehaviour, whose output was right (its run started a
  second search: 3 execve under strace, 1 now); e176b1f passes the 27 that ba2df21 regressed and fails the 23 the
  bound and TLC's equality add.
- test/replay-fuzz.mjs --tlc --prior e176b1f,ba2df21 at 1 and 3 workers, default and -frontier-mb 0 (modes 1w, mb0,
  3w, 3w-mb0): seeds 511 to 514, 2,500 each, every family, and seed 520, 2,000 of setBound, lazyEq and boundCache:
  12,000 specifications. Every one held to TLC's verdict has TLC's kind of verdict in every mode and TLC's counts;
  225 print otherwise than TLC, each as e176b1f prints (193 counted as differing from TLC as e176b1f does, 32 as TLC's
  verdict with e176b1f's prints), the filter enumeration above. 7 are ba2df21's own output (the build before this
  round). 4 no rule explains: 3 a level-reading definition with 3 workers, whose output varies from run to run
  among the same outcomes under ba2df21 (6 to 8 runs each), and F520002083, the filter enumeration above, where
  this build prints one line TLC does not and e176b1f and ba2df21 three. On ba2df21, seed 530 (800 specifications
  of setBound, lazyEq, boundCache and emptyFactor, prior e176b1f): 75 differences, 37 of them the step cache answering
  where it is off fails, the rest verdicts and prints the count ahead and the equality got wrong.
- The Minds corpus (40 E2B copies, phase 1's harness, builds alternating per row: the release build of 73d0db3,
  ba2df21's code, against this round's head): 3,428 rows, 6,692 rows and modes, each with the same verdict, states,
  generated count and trace length under both (1,992 pass, 4,652 violate, 46 time out and 2 run out of memory under
  both). Sums of medians where both answer: 1.003 of ba2df21's at one worker, 1.002 at 4 (passing 1.001 and 1.003,
  violating 1.006 and 0.986). 46 rows of 1 s or more were over 1.05x, most from one run each; rerun as a panel (3
  runs per build, alternating, both modes) their median was 1.004, and the three still over 1.05x took 1.015, 1.000
  and 1.000 at one worker and 0.965 to 0.986 at 4 with 7 runs each; owner-effects/mind_live (365 s) 1.020 at 4 and
  0.980 at one. Peak RSS where both use 100 MiB or more: median 1.000; the 7 rows over 1.1x in one run were at 1.012
  or less in the panel but owner-effects/store_clock_bell at one worker, whose runs peak at 142 or 181 MiB under
  either build.

### PR #3's second review: fix round 2

The second review (c3a504a) found two places where the bound at construction answered where TLC 1.7.4 fails, a
cache it ignored, and huge factors built whole. Fixes, each a commit with replay cases built from the review's
repros (each such case fails on c3a504a and has TLC's kind of verdict):

- c8adc6d, ea71dc5 (UNION): TLC combines UNION at once only when the set and every element of it are explicit sets
  (UnionValue.union: `canCombine = (val instanceof SetEnumValue)`, then each element); otherwise a UnionValue, built
  with every element of every set its enumerator meets, duplicates too, and that enumerator walks the set's own
  (`this.Enum = ((Enumerable)set).elements()`), so a set an unconverted lazy \cup holds on both sides comes twice.
  UNION (SUBSET (1..18)) of a filter or of a lazy \cup (C_UN1, P_UN2, P_UN3, P_UN4, P_UN11), and the fuzzer's UNION
  ((SUBSET (1..16)) \cup (SUBSET (2..17))) (1,048,576 elements, 802,816 from distinct sets), now fail as in TLC
  (`value::enumerated`). 7 cases.
- c54aba7, 07a3b5d, c12c829 (mk_set's callers): each against what TLC runs for it. SubBag is Bags.tla's definition
  (TLC overrides every other operator of the module), which builds every subbag through comprehensions and unions a
  ValueVec at a time, and first enumerates RSB's domain `UNION {[S -> 1..Biggest] : S \in SUBSET DOMAIN B}`,
  normalizing it, which builds each [S -> 1..Biggest]: it fails past 1,000,000 subbags and past 1,000,000 functions
  in [DOMAIN B -> 1..Biggest] (SubBag([a |-> 1, b |-> 1001]), 2,004 subbags, fails in TLC), and on a count that is
  not a positive integer (B is not in RSB's domain). Range and ToSet are CommunityModules' comprehensions (`{f[x] : x
  \in DOMAIN f}`, no Java override): more than 1,000,000 values fail. The others build into a ValueVec of their size
  (a set literal, Permutations, SetToSeqs, RandomSubset, RandomSetOfSubsets, SimplePath, Suffixes, AllSubSeqs,
  IODeserialize, a permutation of a set) or are bounded where they are built (a comprehension), as before. 12 cases.
- 32729d6 (a converted union): once TLC converts a SetCupValue or UnionValue (`convertAndCache`, which fingerPrint,
  size and permute call), its enumerator gives that built set's elements (`return this.cupSet.elements()`), so a
  larger union of one counted or fingerprinted holds its distinct elements (F1, F2, C_BC3c). The cache does not say
  so, as this build also caches a set it enumerates (\E), which TLC does not convert: `SetV::converted` is set where
  TLC fingerprints or counts the set, not by a comparison (TLC keeps only the left side's conversion), not where this
  build hashes what TLC does not fingerprint (a recursive function's memo, a simulation's index, conformance). The
  codec writes it (T_CUP_CONVERTED, T_UNION_CONVERTED), so a spilled state or one handed to a worker keeps it, as
  TLC's state queue writes the built set (`cupSet.write(vos)`): F2 answers in every mode. A set taken as unconverted
  is counted with its duplicates, which can only refuse (the fuzzer's `cachedLazy` refusals are this: `S = S`,
  `S # {}` and `{S, S}`, which convert S in TLC, before a larger union of it). 4 cases.
- 207d7b1 (not in the review): `word_ahead` took a lazy set's word from the elements an enumeration cached, so a
  successor holding a product of 1,001,000 tuples, or SUBSET (1..19) \cup SUBSET (1..19), after \E over it was kept
  where TLC fails fingerprinting it; e176b1f, ba2df21 and c3a504a answered at one worker. It now does so only where
  the cache is what TLC builds (no more than SET_BOUND elements, and a union TLC converted). 2 cases.
- a65399a (huge factors): building a set of tuples, records or functions under the bound built each factor and the
  range whole, unbounded, so a factor of 49,999,000 tuples ran out of memory (F3) and one of 100,000,000 met
  upstream's bound and printed the behaviour (C_BC20), where TLC's enumerator walks the factor and fails at the
  outer set's 1,000,001st element. With every factor non-empty the set holds at least as many elements as any
  factor, so each is built under the same limit. 3 cases in 3 GB of address space.
- a4296e5 (identity): `set_eq` and `compare` took the same value as equal at once, where TLC's equals and compareTo of
  a set of tuples, records or functions, a filter or a lazy union, intersection, difference or UNION have no test of
  identity (P_EQ5, P_EQ6, P_EQ7, P_EQ24). The shortcut stays for the kinds TLC compares with themselves without
  building them (explicit sets, intervals, Nat and the like, Seq, Any); SUBSET S and [S -> T] answer through their
  kind's rules, as in TLC. 6 cases. SetV grew from 88 to 96 bytes (112 with its Rc, mimalloc's same size class as
  104): no change in peak memory.
- b518aba, a513839, 6050f95 (tests): test/replay-fuzz.mjs families `unionLazy`, `bagRange`, `cachedLazy`, `hugeFactor`
  and `rangeToSet` (drawn only when named), and the count of specifications that answer in some mode where TLC fails
  (`ANSWERS-WHERE-TLC-FAILS`), whatever else explains them. replay-fuzz and replay-tlc now kill a TLC run past its
  timeout as a process group: `sh -c` (dash) ran the command as its child, which kept the output open, so a run
  TLC took long on never ended (five-hour cloud copies died that way and returned nothing).
- 5feb98e, fb7eefd (the review's pre-existing items, which its specifications must not leave answering): a
  difference or intersection of an unconverted lazy \cup is built from its enumerator, which walks the \cup with its
  duplicates (`walked`, and its cache is not taken for that count, `walks_duplicates`), so P_BC13 and P_BC14 fail as
  in TLC; and a set of functions is printed after its domain is built where TLC builds it a ValueVec at a time, so
  ToString([((1..1000) \X (1..1001)) -> {}]) fails as in TLC (P_CV17). 5 cases.

Left as they were (follow-ups): a too-many error from an operator TLC calls through a Java override (Cardinality,
ToString, PrintT) inside Next is reported without the behaviour TLC prints (the review's 4th finding), and \cup does
not start its right side's enumeration before its left side fails (the 6th); both end in an error, which the runner
sends to TLC. An explicit set (and a tuple, record or function holding one) compared with itself still answers at
once where TLC compares its elements, which can fail ({[a : Nat]} = itself): kept for speed. A comparison does not
mark a lazy union converted (TLC keeps the left side's), so `S = S` or `{S, S}` before a larger union of S refuses
where TLC answers. A filter, product or comprehension over an unconverted lazy \cup still enumerates its distinct
elements where TLC's enumerator gives the duplicates (the products bounded by their factors' counts since a65399a).
FiniteSetsExt's kSubset of a finite set is held as an explicit set or counted (Cardinality(kSubset(10, 1..30)) answers,
A28), where TLC 1.7.4 running the module's TLA+ definition (no CommunityModules jar) builds a filter of SUBSET and
fails; with the jar's KSubsetValue it may count as this build does (not run here); likewise \cup and UNION of a small
kSubset count its elements once. A level-reading definition evaluated for a temporal property (F901002839: TLC fails,
"TLCGet(level) was undefined") or under a VIEW (F901002750) gives this build's verdict, as in every earlier build.

Gates (E2B copies, 8 vCPU; 4b798eb, the final code):

- npm test 0: node 156 pass of 160 (4 skipped), community 22 (FiniteSetsExtTests blocked, as listed), workers 27 of
  27, membership 2,832 of 2,832. Replay 290 cases (37 new) in every mode with EVERYSTATE_STEP_CACHE as is, always and
  off, and with EVERYSTATE_TABLE_MB=0. 29 of the 37 fail on c3a504a; the other 8 hold what must not change (a set at
  the bound, an enumeration that converts nothing, SetEqSameWithoutBuilding, and a range TLC walks).
- Grids in each cache setting: values 18,915 same and 1,119 refusals, except-key-type 14,377 and 935, precedence
  2,159, grouping 7, whole models 89 and 7 of 96, membership 2,826 and 6: 0 different and 0 unsound.
- test/replay-tlc.mjs: 191 as TLC, and no older case moved. Of the 37 new cases 14 are as TLC; 18 differ only in the
  behaviour printed with an error on the initial state, which TLC's output as the runner reads it does not hold (15
  older cases differ so too); SetBoundUnionSubsetHeld only in a counts line TLC does not print; and the four Range and
  ToSet cases TLC does not finish in the runner's two minutes (let run, it reaches their kind of verdict).
- The review's specifications (634 under u3r2-verify, u3-verify and u2c-verify/repros2) against TLC 1.7.4 in every
  mode: each repro of the five items has TLC's kind of verdict. 23 answer where TLC fails, each the same on c3a504a
  and ba2df21: 16 configurations with an ALIAS TLC 1.7.4 rejects and 5 specifications that extend IOUtils, which TLC
  runs here without the CommunityModules jar (run without the ALIAS or the IOUtils operator, each has TLC's verdict
  and counts but for the follow-ups below), A28 (kSubset) and F901002839 (a level-reading definition a temporal
  property evaluates; TLC throws). TLC does not finish in 15 to 100 minutes on P_MK4 to P_MK6, P_UN7, F4, A29 and
  C_BC2b, where this build fails as TLC's code does, nor on F920002854 (a deadlock at 3 states here; its set of
  524,288 elements is under the bound).
- test/replay-fuzz.mjs --tlc (TLC 1.7.4) --prior ba2df21, 1 and 3 workers, default and -frontier-mb 0. On c3a504a,
  seed 540, 600 specifications of `unionLazy`, `bagRange`, `cachedLazy` and `hugeFactor`: 171 answer where TLC fails
  (128 SubBag, 43 UNION), and 80 `cachedLazy` refuse: 25 where S is counted or held in a state, each of which 4b798eb
  answers with TLC's verdict and counts (one worker), and 55 where a comparison converts it. On 4b798eb, seeds 541 to
  544 (1,250 each, every family) and 545 (1,000 of `unionLazy`, `bagRange`, `cachedLazy`, `hugeFactor`, `setBound`,
  `lazyEq`, `boundCache`): 0 answer where TLC fails. 3,336 are identical in all four modes and 2,193 have TLC's
  verdict and counts where 0.4.1 differs; 46 differ from TLC: 44 refuse, each a `cachedLazy` comparison (S = S,
  {S, S}, S # {}) before a larger union of S, and 2 print a failed filter's effects otherwise than TLC, as c3a504a
  does; 11 more refuse under the older rules; 104 differ from TLC as ba2df21 does. `rangeToSet`, seed 546 (24, on
  3e511e4; later commits do not touch it): 0 answer where TLC fails; TLC took 29 to 34 minutes on each.

The Minds corpus (E2B copies, 8 vCPU, 14 GB, 600 s at 4 workers and 900 s at one, builds alternating per row;
c3a504a's source as a release build against 4b798eb): 3,428 rows, 6,690 rows and modes, each with the same verdict,
states, generated count and trace length under both (1,991 pass, 4,651 violate, 46 time out and 2 run out of memory
under both). Sums of medians where both answer: 1.002 of c3a504a's at one worker and 1.000 at 4 (passing 1.002 and
0.999, violating 1.004 and 1.007). Peak RSS where both use 100 MiB or more (1,392 rows and modes): median 1.000. 55
rows and modes of 1 s or more were over 1.05x in their corpus runs, most from one run each; rerun as a panel (3 runs
per build, alternating, both modes: 140 rows and modes) their median was 1.000 and the sums 4,838.8 s and 4,839.7 s,
and the three still over 1.05x took 1.030 (person-join/as_designed_pages, 74 s at 4 workers), 1.010 and 1.008 with 7
runs each. 8 rows and modes were over 1.1x in peak RSS in the corpus: owner-sync/three_commits times out under both
(its peak is how far it got); 4 were at 0.995 to 1.010 in the panel; owner-effects/store_clock_bell at one worker
peaks at 142 or 181 MiB under either build (0.790 in the panel); and owner-effects/v4_repair_one_scan_never_lapses
(199 or 249 MiB) and owner-effects/keyless_lost_ring_no_grace (113 or 133 MiB) at one worker peak at either level
under either build: with 15 runs per build, the first reaches the higher level in 11 under each build and the second
in 9 under c3a504a and 7 here, so neither moved.

### Gates of fix round 1 (E2B copies, 8 vCPU; 73d0db3, that round's final code)

- npm test 0: node 156 pass of 160 (4 skipped), community 22 (FiniteSetsExtTests blocked, as listed), workers 27
  of 27, replay 203 cases in all ten modes, membership 2,832 of 2,832. cargo test --release 13 of 13.
  test/store.test.ts with `--features sqlite`: 7 of 7 (upstream's store keeps every state, `hold_elsewhere`).
- Grids with EVERYSTATE_STEP_CACHE as is, always and off: values 18,915 same and 1,119 refusals, except-key-type
  14,377 and 935, precedence 2,159, grouping 7, whole models 89 and 7 of 96, membership 2,826 and 6: 0 different and 0
  unsound in each. Replay 203 of 203 in all ten modes with each cache setting and with EVERYSTATE_TABLE_MB=0 (a new
  epoch, numbering and worker tables at every level).
- test/replay-tlc.mjs: 132 cases as TLC; e176b1f (sync/upstream after PR #2's review rounds), run the same way on
  its own cases, 126. The only differences are this branch's six new cases, each as TLC.
- test/replay-fuzz.mjs --tlc, six modes, seeds 301 to 304, 5,000 each (the generator as the review rounds left it):
  11,330 identical in all six modes, 6,189 with TLC's verdict and counts where 0.4.1 differs, 152 errors where TLC
  fails too, 222 differing only in printed values, 806 printing only with each effect of a failed filter once, 114
  precedence conflicts SANY reports, 46 refusals where TLC answers, 465 effects with no archive (each effect once),
  239 worker cases as its rules allow, 45 timed out under 0.4.1, and 392 outside its rules, each classified with
  TLC run on it: 346 have 0.4.1's verdict and counts in every mode (a lazy set or an interval printed as TLC prints
  it 237, a level-reading definition 74, TLCSet("exit") 34, an ALIAS's TLCGet("level") 1), 4 have TLC's in every
  mode, and 42 give another verdict in some mode: 41 level-reading definitions and TLCSet("exit") whose verdict
  with workers varies from run to run, each outcome one 0.4.1 or e176b1f gives too (2 to 60 runs each with 3
  workers), and F301005687, which passes under sync/upstream and here where TLC reports `Invariant Inv is violated`
  and 0.4.1 a deadlock (a zero-argument definition holding a filter that reads the level, which TLC evaluates once):
  a follow-up for the parity layer. No behaviour is lost with an archive (on 1e82892, before the archive kept what
  it cannot serialize, 20 were), and the one-worker modes agree on every specification.
- The set bound counts a set only after what TLC's enumeration evaluates, in its order: eleven shapes with printing
  and failing domains, ranges and factors (compared, held, in a set of sets) print and fail as e176b1f does, and
  as TLC 1.7.4 does but where e176b1f differs from it; three are replay cases (SetBoundOrder*).
- The set bound's probes rerun on the final binary (73 of the first 75, and the 12 past an int): 82 of 85 as
  TLC 1.7.4; TLC finishes 2 of the others in no 90 s, and `\E` over 2^40 functions is the follow-up above.
- release-minds.yml dispatched on the branch (67a3f3d, 16739cd, ed7719d, 6d6422e; the binary of 73d0db3 is
  6d6422e's): the four platforms build and pass the smoke test.

### The Minds corpus

E2B copies, 8 vCPU, 14 GB, 600 s at 4 workers and 900 s at one, phase 1's harness, builds alternating per row; 3,428
rows. Corpus 1 ran 0.4.1, upstream e019e61, release 1, release 2 (85a89b2), sync/upstream ef6e0d8 and 6ad469e (this
branch before its rebuilds); corpus 4 ran e176b1f (sync/upstream after PR #2's review rounds) and the final binary
(73d0db3). Between them, corpus 2 (f5cd252, 67a3f3d, 6ad469e), corpus 3 (a829dbc, 56d2dd6) and a speed run of the
297 rows of 10 s or more (f5cd252, 67a3f3d, 16739cd) measured the fingerprint set's load and the archive's deltas.

- **Verdicts and counts.** No build gives a wrong verdict. This branch and e176b1f agree on every verdict and on the
  counts of every row both answer (3,356 at 4 workers, 3,261 at one); violating rows stop at other counts than 0.4.1
  and release 1 and 2 (55 to 71 rows), as under upstream and every sync/upstream (upstream checks an initial state as
  it is found). At 4 workers this branch answers 3,380 rows, release 2 3,368, release 1 and e176b1f 3,356, upstream
  3,302, 0.4.1 3,275; its 2 rows out of memory run out under every build.
- **Time** (rows every build answered, sums of medians). At 4 workers 1.01 of e176b1f's (passing 1.02, violating
  0.93), 0.69 of release 1's, 0.90 of release 2's; at one worker 1.02, 0.90 and 0.96. What is over sync/upstream is
  the window, the queue and the archive: with -no-trace a long passing row runs at 1.00 to 1.025 of it.
- **Peak RSS.** At 4 workers, median 0.45 of e176b1f (no row over 1.2), 0.60 of release 1 (15 of 370 rows over 1.2),
  0.98 of release 2; at one worker 0.97 and 0.65.
- **The memory gate.** Of the 63 rows that 0.4.1, upstream or sync/upstream run out of memory on at 4 workers, release
  1 answers 30, release 2 38 and this branch 48: all of release 1's and 18 where release 1 times out or runs out of
  memory. 18 of the 30 finish within release 1's peak RSS. The other 12 are temporal-property rows at 1.08 to 1.40
  of release 1's RSS in 0.41 to 1.04 of its time: liveness decodes every state once and keeps it while the states fit
  the frontier budget, as release 2 does. `-frontier-mb` trades that away (67a3f3d: latch_born 287 s 6,278 MiB by
  default, 305 s 2,755 MiB at 1024, release 1 307 s 4,504 MiB; v4_sweep_one_live 189 s 9,325 MiB, 456 s 3,452 MiB,
  release 1 267 s 8,199 MiB); no setting beats release 1 on both, so the default stays release 2's.
- **-frontier-mb 0 on the largest rows** (the final binary, 4 workers): on the 36 to 45 million-state rows 1,491 to
  1,692 MiB, against release 2's 1,450 to 1,610 and release 1's 1,451 on the one it finishes within 1,200 s, at
  release 2's speed; on the 2 to 4 million-state rows 113 to 238 MiB at one worker (release 1 106 to 211) and 175 to
  328 at 4 (release 1 135 to 228), where each worker interns the states it expands in its own table.
