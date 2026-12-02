#!/usr/bin/env node
// Differential fuzzing of traces of states that are no longer held, against everystate 0.4.1, which held
// every state. Each random specification is aimed at what a trace of dropped states can get wrong:
// - (round 3) a VIEW or SYMMETRY that leaves variables out, lazy sets (SUBSET, \X, [D -> R], record sets,
//   intervals, filters, unions and differences of them) shared through a LET or a definition across
//   successors and also written as their elements, so that equal values are represented differently;
//   ToString and PrintT on them, which print the representation; action properties, invariants and guards
//   that enumerate them, which fill the caches a value carries; TLCGet and TLCSet, and
//   TLCSet("exit", TRUE) on a branch that only a wrong state takes;
// - (round 4) a set filter definition, or a function of one, whose predicate reads TLCGet("level"),
//   tested for membership at one level and enumerated at another (`levelDef`); z' = y where y is an
//   interval in one initial state and its elements in another, then ToString(z), with up to 1100 initial
//   states so that the step cache warms (`stepCache`); intersections, differences and unions of lazy sets
//   held in a state and tested for membership with values of another type, past the 1024 states at which
//   the sequential search starts spilling (`lazyOps`).
// - (round 5) effects (`effects`): an ALIAS that prints and runs a command, a command or a file write in
//   a constant (CONSTANT C <- Op), in the set an action is split over, in the symmetry set, in an ASSUME,
//   in a temporal property or the set it quantifies over, or in a step; what they leave in side.log and
//   side.csv is part of the output. Workers and one worker that disagree (`disagree`): a set filter
//   reading the level in a definition the initial predicate uses, and z' = y across an interval and its
//   elements under a temporal property, so that each thread's caches decide what the search finds.
// - (speed 1) a successor fingerprinted ahead of its turn (`prefetch`): one that ends the search or reads
//   a count, the level or a register, followed by successors whose filters have effects, read the level
//   or the counts, fail or enumerate a large set.
// - (upstream 2, fix 1) printing (`printEmpty`): a product, record set or set of functions with an empty
//   factor or a singleton range beside a huge base, or whose count passes an int, held in a state and printed
//   by the behaviour, PrintT, ToString (which a step's successor depends on) and an ALIAS; a print that fails
//   on one part beside parts that print, run a command, set a register or call ToString themselves
//   (`printError`); a set filter inside SUBSET, a product, a record set or a set of functions beside a huge
//   base, assigned under a VIEW that leaves it out (`settleView`); `\in` and BagIn of a variable that holds a
//   set in one state and a tuple, record, function or bag in another (`memberKind`), whose output must also
//   be the same with the step cache off and given to every unit. A difference from 0.4.1 in the first two is
//   TLC's only where what the specification printed is TLC's too.
// - (upstream 2, fix 2) a product, record set or set of functions with an empty factor beside one TLC cannot
//   count or enumerate, one whose count passes an int, one that fails, or one with an effect, enumerated,
//   compared, counted by Cardinality or printed (`emptyFactor`); a VIEW reading TLCGet("level") with an
//   invariant, an action property, a SYMMETRY or a CONSTRAINT, where 3 workers must find one worker's verdict
//   (`levelView`); a filter taken out of a set or a bag by a step the step cache records, huge ones in 3 GB of
//   address space (`deltaRemoval`, with the step cache's oracle); a filter that prints or runs a command and
//   fails, nested under SUBSET, \cup, \cap, \, UNION, a product or a record set, printed by a message, a
//   behaviour, -json, an ALIAS or a dot graph, whose effect must run once in every mode (`printFailed`).
// - (upstream 3, fix 1) sets near and past TLC's bound of 1,000,000 elements built as products, records, functions,
//   filters, \cup, \cap, \, UNION and comprehensions, alone or beside an empty factor and a filter that prints,
//   fails or sets a register, held in a state, compared, counted or quantified over (`setBound`); two sets of tuples,
//   records or functions compared, with parts huge, empty, unequal, failing, printing or not enumerable (`lazyEq`);
//   a step that adds elements to a set of 999,999 or 1,000,000 with the step cache warm (`boundCache`, with the step
//   cache's oracle). 0.4.1 has neither the bound nor TLC's equality of two such sets, so in these every mode must give
//   TLC's verdict, counts and printed lines (`tlcVerdict`), with TLC run on every specification (--tlc), where 0.4.1
//   times out too; a mode that differs from TLC as the prior build (--prior) does is counted apart.
// - (upstream 3, fix 2) where TLC holds a set lazily and builds it with its duplicates: UNION of SUBSET, of a filter
//   or of a lazy \cup, held, counted, compared, quantified over or tested for membership (`unionLazy`); SubBag near
//   and past 1,000,000 subbags (`bagRange`) and Range and ToSet near and past 1,000,000 values (`rangeToSet`, drawn
//   only when named: TLC takes about half an hour on each, applied in a step), which TLC evaluates as comprehensions; a lazy \cup or
//   UNION with duplicates counted, compared, quantified over or held in a state, then inside a larger one
//   (`cachedLazy`: TLC gives the distinct elements of one it has converted, all of them of one it has not); a set of
//   tuples, records or functions whose factor or range holds up to 100,000,000 tuples, built by a step
//   (`hugeFactor`). All held to TLC's verdict. Every specification held to TLC's verdict that answers in some mode
//   where TLC fails is also counted on its own (`ANSWERS-WHERE-TLC-FAILS`), the one wrong verdict for a runner that
//   sends every error to TLC.
// The whole output (verdict, counts, every trace state and action, what PrintT printed, the files the
// specification wrote, exit status), apart from times and the worker count, must be the one 0.4.1 prints
// with one worker, in every mode of test/replay.mjs: one worker, every state spilled (-frontier-mb 0), 3
// workers on every level, 3 workers with every state spilled, and the last two with no archive
// (EVERYSTATE_ARCHIVE_MB=0), where a behaviour of dropped states is printed by a new search with one
// worker. Every output must also be coherent
// (`incoherent`): no line twice or out of order, no pass after a violation, the counts after the start of
// the temporal checking those of the line before it.
//
// usage: node test/replay-fuzz.mjs --base <0.4.1 binary> [--bin <binary>] [--n 1000] [--seed 1]
//          [--from I] [--jobs N] [--timeout SEC] [--keep DIR] [--print] [--tlc <command>] [--modes 1w,3w]
//   --modes runs the modes named (1w, mb0, 3w, 3w-mb0, mb0-noarch, 3w-mb0-noarch); all six by default.
//   The version in the banner is not compared.
//   specification I of seed S is F<S * 1000003 + I>; --from starts at I (to run one again: --n 1)
//   --print writes the specification of seed --seed (an index of 0) and stops.
//   --families draws only from the families named (views, levelDef, stepCache, lazyOps, effects, disagree,
//   prefetch, printEmpty, printError, settleView, memberKind, emptyFactor, levelView, deltaRemoval, printFailed,
//   setBound, lazyEq, boundCache, unionLazy, bagRange, cachedLazy, hugeFactor, rangeToSet; comma-separated; rangeToSet
//   only when named).
//   --prior <binary>[,<binary>...] counts apart a difference not explained by the rules below whose output in every
//   mode that differs is one of those binaries' too (the builds before a round of fixes, tried in turn): neither made
//   nor fixed by the round. A binary that predates -frontier-mb runs those modes without it.
//   --tlc runs TLC (a command that takes TLC's arguments) on a specification whose output is the same in
//   every mode but not 0.4.1's: it is counted apart when its verdict is TLC's and not 0.4.1's (TLC tests
//   both sides of a difference on membership, which 0.4.1 did not once it had the elements).
// A specification whose output under 0.4.1 is not the same twice is counted apart, not compared. Where the
// output is not 0.4.1's at one worker by design, it is counted apart when it is what the design says:
// - with no archive, a behaviour of dropped states after the search ran a command, wrote a file or printed a line:
//   0.4.1's verdict, counts and files without the behaviour (and without what an ALIAS printed or ran),
//   with a line on standard error;
// - with workers (0.4.1's own workers differ from its one worker: each thread caches a definition when it
//   first evaluates it, and its own steps), the whole output as 0.4.1 with 3 workers prints it, since a
//   behaviour is printed from the states the search found; with no archive, where every state was
//   dropped, a violation with the report one worker prints, when the new search with one worker finds the
//   same violation with the same counts at the same point of the output, otherwise the search's verdict
//   and counts without the behaviour, as 0.4.1 with 3 workers prints them, with a line on standard error.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';

const args = process.argv.slice(2);
const opt = (n, d) => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : d; };
const here = import.meta.dirname;
const BASE = opt('--base') && path.resolve(opt('--base'));
const BIN = path.resolve(opt('--bin', path.resolve(here, '../target/release/everystate')));
const N = Number(opt('--n', 1000)), SEED = Number(opt('--seed', 1)), FROM = Number(opt('--from', 0)), JOBS = Number(opt('--jobs', Math.max(1, os.cpus().length >> 1)));
const TIMEOUT = Number(opt('--timeout', 20)) * 1000;
const par = { EVERYSTATE_PAR_MIN: '1', EVERYSTATE_PAR_CHUNK: '1' };
const noArchive = { EVERYSTATE_ARCHIVE_MB: '0' };
const ALL_MODES = {
  '1w': ['1 worker', [], {}],
  'mb0': ['-frontier-mb 0', ['-frontier-mb', '0'], {}],
  '3w': ['3 workers', ['-workers', '3'], par],
  '3w-mb0': ['3 workers -frontier-mb 0', ['-workers', '3', '-frontier-mb', '0'], par],
  'mb0-noarch': ['-frontier-mb 0 with no archive', ['-frontier-mb', '0'], noArchive],
  '3w-mb0-noarch': ['3 workers -frontier-mb 0 with no archive', ['-workers', '3', '-frontier-mb', '0'], { ...par, ...noArchive }],
};
const MODES = opt('--modes', Object.keys(ALL_MODES).join(',')).split(',').map(m => ALL_MODES[m] ?? (() => { throw new Error(`unknown mode ${m}`); })());
const TLC = opt('--tlc', '');
const PRIORS = opt('--prior') ? opt('--prior').split(',').map(p => path.resolve(p)) : [];
const PRIOR = PRIORS.join(', ');
// A prior build's output in a mode; one that predates -frontier-mb (which changes how much is held and never what
// is printed) runs that mode without it.
async function runPrior(prior, dir, name, flags, env) {
  const r = await run(prior, dir, name, flags, env);
  if (!/unrecognized option: -frontier-mb/.test(r.out)) return r.out;
  return (await run(prior, dir, name, flags.filter((f, i) => f !== '-frontier-mb' && flags[i - 1] !== '-frontier-mb'), env)).out;
}

function rng(seed) { // mulberry32
  let a = seed >>> 0;
  const next = () => { a = (a + 0x6D2B79F5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const int = n => Math.floor(next() * n);
  return { int, pick: xs => xs[int(xs.length)], chance: p => next() < p, shuffle: xs => { const a = [...xs]; for (let i = a.length - 1; i > 0; i--) { const j = int(i + 1); [a[i], a[j]] = [a[j], a[i]]; } return a; } };
}

// ---- values, to write a lazy set out as its elements ----
// A number or a string, or { k: 's' | 't' | 'r' | 'f', ... }: a set (elements sorted by key, no
// duplicates), a tuple, a record, a function.
const key = v => JSON.stringify(v);
const mkset = es => { const m = new Map(es.map(e => [key(e), e])); return { k: 's', e: [...m.keys()].sort().map(k => m.get(k)) }; };
const range = (lo, hi) => Array.from({ length: Math.max(0, hi - lo + 1) }, (_, i) => lo + i);
const subsets = es => es.reduce((acc, e) => acc.concat(acc.map(s => [...s, e])), [[]]).map(mkset);
const fcns = (dom, rng) => dom.reduce((acc, d) => acc.flatMap(f => rng.map(v => [...f, [d, v]])), [[]]).map(ps => ({ k: 'f', e: ps }));
function tla(v) {
  if (typeof v === 'number') return String(v);
  if (typeof v === 'string') return JSON.stringify(v);
  if (v.k === 's') return `{${v.e.map(tla).join(', ')}}`;
  if (v.k === 't') return `<<${v.e.map(tla).join(', ')}>>`;
  if (v.k === 'r') return `[${v.e.map(([n, x]) => `${n} |-> ${tla(x)}`).join(', ')}]`;
  return v.e.length ? `(${v.e.map(([d, x]) => `${tla(d)} :> ${tla(x)}`).join(' @@ ')})` : '<<>>';
}

// ---- the specification ----
// x drives the behaviour and is always in the view; y holds the sets; z marks the successors whose sets
// are enumerated (by the action property, the invariant or a guard); w, when there is one, is a second
// payload the view also leaves out.
function specViews(r, name) {
  // Half the specifications have the shape a wrong or lost trace needs (nothing else enumerates the set
  // the successors share, nothing order-dependent keeps every state, the successor that enumerates it
  // comes first); the other half are drawn freely.
  const focus = r.chance(0.5);
  const sym = r.chance(0.15);
  // the base of a lazy set, sometimes depending on the state (then a LET over it is not a constant): its
  // text and its elements at a value of x (null: not written out)
  const base = () => sym
    ? r.pick([['P', null], ['{CHOOSE p \\in P : TRUE}', null], ['(P \\cup {})', null]])
    : r.pick([['{0, 1}', () => [0, 1]], ['{1, 2}', () => [1, 2]], ['{x % 3, 1}', x => [...new Set([x % 3, 1])].sort()], ['(0..1)', () => [0, 1]],
      ['{"a", "b"}', () => ['a', 'b']], ['{}', () => []], ['{x % 4}', x => [x % 4]], ['(1..(x % 3 + 1))', x => range(1, x % 3 + 1)]]);
  const preds = [['Cardinality(e) > 0', e => e.e.length > 0], ['TRUE', () => true], ['TLCGet("level") > 1', null], ['e # {}', e => e.e.length > 0], ['Cardinality(e) # 1', e => e.e.length !== 1]];
  // a set as a lazy value: { t: its text, v: x => its elements, or null }
  const lazy = () => {
    const [b, bv] = base();
    const of = f => x => { if (!bv) return null; const v = f(bv(x), x); return v && v.e.length <= 64 ? v : null; };
    const [pt, pf] = r.pick(preds);
    const lo = r.int(3), hi = 1 + r.int(4), k = r.int(3);
    return r.pick([
      { t: `SUBSET ${b}`, v: of(e => mkset(subsets(e))) },
      { t: `SUBSET ${b}`, v: of(e => mkset(subsets(e))) },
      { t: `(${b}) \\X {0, 1}`, v: of(e => mkset(e.flatMap(a => [0, 1].map(c => ({ k: 't', e: [a, c] }))))) },
      { t: `[${b} -> {0, 1}]`, v: of(e => mkset(fcns(e, [0, 1]))) },
      { t: `[f : ${b}, g : {0, 1}]`, v: of(e => mkset(e.flatMap(a => [0, 1].map(c => ({ k: 'r', e: [['f', a], ['g', c]] }))))) },
      sym ? { t: `SUBSET ${b}`, v: () => null } : { t: `${lo}..${hi}`, v: () => mkset(range(lo, hi)) },
      sym ? { t: `[${b} -> {0, 1}]`, v: () => null } : { t: `x..x + ${k}`, v: x => mkset(range(x, x + k)) },
      { t: `{e \\in SUBSET ${b} : ${pt}}`, v: pf ? of(e => mkset(subsets(e).filter(pf))) : () => null },
      { t: `{e \\in [${b} -> {0, 1}] : ${r.pick(['TRUE', 'TLCGet("level") > 1'])}}`, v: () => null },
      { t: `(SUBSET ${b}) \\cup {{}}`, v: of(e => mkset(subsets(e))) },
      { t: `(SUBSET ${b}) \\ {{}}`, v: of(e => mkset(subsets(e).filter(s => s.e.length))) },
      { t: `UNION {SUBSET ${b}, {{}}}`, v: of(e => mkset(subsets(e))) },
      { t: `SUBSET SUBSET ${b}`, v: of(e => e.length <= 2 ? mkset(subsets(subsets(e))) : null) },
    ]);
  };
  // the same set written another way: its elements most often (no evaluation touches the lazy set then)
  const written = (s, v) => {
    const other = r.pick([`{v : v \\in ${s}}`, `{v \\in ${s} : TRUE}`, `${s} \\cap ${s}`, s]);
    return v && r.chance(focus ? 0.9 : 0.75) ? tla(v) : other;
  };
  const nv = r.chance(0.3) ? 4 : 3;
  const vars = nv === 4 ? ['x', 'y', 'z', 'w'] : ['x', 'y', 'z'];
  const vt = `<<${vars.join(', ')}>>`;
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, Sequences, TLC'];
  if (sym) L.push('CONSTANT P');
  L.push(`VARIABLES ${vars.join(', ')}`);
  // definitions shared by every successor (a top-level constant is evaluated once per thread)
  const defs = [];
  const nd = r.int(3);
  for (let i = 0; i < nd; i++) {
    const d = lazy();
    defs.push({ t: `D${i}`, v: () => d.v(0) });
    L.push(`D${i} == ${d.t.replaceAll(/\bx\b/g, '0')}`);
  }
  const anySet = () => (defs.length && r.chance(0.4)) ? r.pick(defs) : lazy();
  const width = r.chance(0.1) ? 1100 : r.pick([0, 0, 1, 3, 20, 200]);
  const warm = defs.length && r.chance(0.3) ? ` /\\ Cardinality(${r.pick(defs).t}) >= 0` : '';
  const initW = nv === 4 ? ` /\\ w = ${r.chance(0.5) ? '{}' : anySet().t}` : '';
  L.push(`Init == x \\in 0..${width} /\\ y = ${r.chance(0.8) ? '{}' : anySet().t} /\\ z = 0${initW}${warm}`);
  // the branch: from x = width, successors with the same view and the set shared, or written out
  const B = width;
  let s0 = anySet();
  // (a filter makes the state be kept; an interval is told from its elements by the fingerprint too)
  for (let i = 0; focus && i < 8 && /\{e \\in|\.\./.test(s0.t); i++) s0 = anySet();
  const s0v = s0.v(B);
  const shared = r.chance(0.7);
  const keepW = nv === 4 ? (r.chance(0.5) ? ' /\\ w\' = w' : ` /\\ w' = ${r.pick(['s', '{}', written('s', s0v)])}`) : '';
  // the order that hid a wrong state before: a successor that enumerates the set, one that holds it, one
  // that holds its elements
  const first = [
    `(x' = ${B} /\\ z' = 1 /\\ y' = s${keepW})`,
    `(x' = ${B + 1} /\\ z' = 0 /\\ y' = s${keepW})`,
    `(x' = ${B + 1} /\\ z' = 0 /\\ y' = ${written('s', s0v)}${keepW})`,
  ];
  const more = [];
  if (r.chance(0.3)) more.push(`(x' = ${B + 1} /\\ z' = 1 /\\ y' = s${keepW})`);
  if (r.chance(0.2)) more.push(`(x' = ${B + 1} /\\ z' = 0 /\\ y' = ${lazy().t}${keepW})`);
  if (r.chance(0.2)) more.push(`(x' = ${B + 1} /\\ z' = 0 /\\ y' = ${written('s', s0v)}${keepW})`);
  const succ = focus || r.chance(0.5) ? [...first, ...r.shuffle(more)] : r.shuffle([...first, ...more]);
  const s0t = s0.t;
  const guard = r.pick(focus ? ['', ' /\\ PrintT(<<"branch", s>>)', ' /\\ TLCGet("level") >= 0'] : ['', '', ' /\\ \\E e \\in s : TRUE', ' /\\ Cardinality(s) >= 0', ' /\\ PrintT(<<"branch", s>>)', ' /\\ TLCGet("level") >= 0']);
  const branch = shared
    ? [`  \\/ /\\ x = ${B}`, `     /\\ LET s == ${s0t}`, `        IN /\\ TRUE${guard}`, `           /\\ \\/ ${succ.join('\n              \\/ ')}`]
    : [`  \\/ /\\ x = ${B}${guard.replaceAll(/\bs\b/g, `(${s0t})`)}`, `     /\\ \\/ ${succ.map(t => t.replaceAll(/\bs\b/g, `(${s0t})`)).join('\n        \\/ ')}`];
  const steps = [...branch];
  // the other initial states go nowhere (they stutter, or end in states of their own)
  if (width > 0) steps.push(`  \\/ /\\ x < ${B} /\\ x' = ${r.pick(['x', `x + ${B + 1000}`, `${B + 1000}`])} /\\ y' = ${r.chance(0.8) ? '{}' : 'y'} /\\ z' = ${r.chance(0.7) ? '0' : '1'}${nv === 4 ? " /\\ w' = w" : ''}`);
  if (width > 0) steps.push(`  \\/ /\\ x > ${B + 999} /\\ x' = x /\\ y' = y /\\ z' = z${nv === 4 ? " /\\ w' = w" : ''}`);
  // then a chain that reads how y is represented, to a violation (or not)
  const len = 1 + r.int(3);
  let at = B + 1;
  for (let k = 0; k < len; k++) {
    const look = r.pick([
      '', '',
      ` /\\ ToString(y) = ToString(${r.chance(0.5) ? s0t.replaceAll(/\bx\b/g, String(B)) : 'y'})`,
      ` /\\ PrintT(<<"at", x, y>>)`,
      ` /\\ (IF ToString(y) = ToString(${s0t.replaceAll(/\bx\b/g, String(B))}) THEN TRUE ELSE TLCSet("exit", TRUE))`,
      ` /\\ (\\A e \\in y : TRUE)`,
      focus ? '' : ` /\\ TLCSet(1, x)`,
      ` /\\ (IF ToString(y) # ToString(${s0t.replaceAll(/\bx\b/g, String(B))}) THEN TLCSet(2, 1) ELSE TRUE)`,
    ]);
    const ny = r.pick(['y', 'y', '{}', lazy().t.replaceAll(/\bx\b/g, String(at))]);
    const nw = nv === 4 ? ` /\\ w' = ${r.pick(['w', '{}'])}` : '';
    if (look.includes('y') && ny !== 'y' && r.chance(0.3)) {
      // a second branch: whether the next step can be taken depends on the representation
      steps.push(`  \\/ /\\ x = ${at}${look} /\\ x' = ${at + 1} /\\ y' = ${ny} /\\ z' = 0${nw}`);
      steps.push(`  \\/ /\\ x = ${at} /\\ x' = ${at + 50} /\\ y' = {} /\\ z' = 0${nw}`);
    } else {
      steps.push(`  \\/ /\\ x = ${at}${look} /\\ x' = ${at + 1} /\\ y' = ${ny} /\\ z' = 0${nw}`);
    }
    at++;
  }
  const end = at;
  const stutterEnd = r.chance(0.8);
  if (stutterEnd) steps.push(`  \\/ /\\ x \\in {${end}, ${end + 49}} /\\ UNCHANGED ${vt}`);
  L.push('Next ==', ...steps);
  // the view leaves y (and w) out, or keeps a part of them
  const view = r.pick(focus ? ['x', '<<x, z>>'] : ['x', 'x', '<<x, z>>', '<<x, Cardinality(y) > 1>>', '<<x, y>>']);
  L.push(`View == ${view}`);
  const props = [];
  if (focus || r.chance(0.6)) props.push(['ActProp', `[][z' = 1 => \\E a \\in y' : TRUE]_${vt}`]);
  if (r.chance(0.15)) props.push(['ActPrint', `[][z' = 1 => PrintT(<<"act", y'>>)]_${vt}`]);
  if (!focus && r.chance(0.1)) props.push(['ActReg', `[][TLCSet(3, x)]_${vt}`]);
  for (const [n, d] of props) L.push(`${n} == ${d}`);
  const inv = [`x # ${r.chance(0.8) ? end : end + 5}`];
  if (r.chance(0.5)) inv.push(r.pick(['z = 1 => \\A a \\in y : TRUE', 'z = 1 => Cardinality(y) >= 0', `z = 1 => \\E a \\in ${defs.length ? r.pick(defs).t : 'SUBSET {1}'} : TRUE`]));
  if (r.chance(0.1)) inv.push('PrintT(<<"inv", x, y>>)');
  if (!focus && r.chance(0.05)) inv.push('TLCSet(4, x)');
  if (r.chance(0.05)) inv.push(`x # ${B + 1} \\/ TLCGet("level") < 100`);
  L.push(`Inv == ${inv.map(i => `(${i})`).join(' /\\ ')}`);
  if (r.chance(0.15)) L.push(`Alias == [x |-> x, y |-> y, shown |-> ToString(y)${r.chance(0.3) ? ', lvl |-> TLCGet("level")' : ''}]`);
  if (sym) L.push('Perms == Permutations(P)');
  L.push('====');
  const cfg = [];
  if (sym) cfg.push('CONSTANT P = {p1, p2}');
  cfg.push('INIT Init', 'NEXT Next');
  if (!sym || r.chance(0.6)) cfg.push('VIEW View');
  if (sym) cfg.push('SYMMETRY Perms');
  for (const [n] of props) cfg.push(`PROPERTY ${n}`);
  cfg.push('INVARIANT Inv');
  if (L.some(l => l.startsWith('Alias =='))) cfg.push('ALIAS Alias');
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: stutterEnd || r.chance(0.5) ? [] : ['-deadlock'] };
}


// ---- round 4 ----
const BASES = [['{0, 1}', [0, 1]], ['{1, 2}', [1, 2]], ['(0..1)', [0, 1]], ['{}', []], ['{0}', [0]]];
// x drives the behaviour; the other initial states (x in 1..width) go nowhere of interest
function initStates(r) {
  return r.pick([0, 0, 3, 20, 300, 1100]);
}
function finish(L, cfg, view, r) {
  if (view) cfg.push('VIEW View');
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: r.chance(0.5) ? [] : ['-deadlock'] };
}

// A set filter whose predicate reads the level, in a definition or a function: one step asks whether a
// set is in it, which does not enumerate it, another enumerates it, at another level.
function specLevelDef(r, name) {
  const [b] = r.pick(BASES);
  const pred = `TLCGet("level") ${r.pick(['=', '>=', '<', '#'])} ${1 + r.int(3)}`;
  const filter = `{e \\in SUBSET ${b} : ${pred}}`;
  const asFcn = r.chance(0.3);
  const D = asFcn ? 'F[0]' : 'D';
  const width = initStates(r);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', 'VARIABLES x, y'];
  L.push(asFcn ? `F[n \\in {0, 1}] == IF n = 0 THEN ${filter} ELSE F[0]` : `D == ${filter}`);
  L.push(`Init == x \\in 0..${width} /\\ y = 0`);
  const uses = [
    `IF {} \\in ${D} THEN 1 ELSE 0`, `IF {0} \\in ${D} THEN 1 ELSE 0`, `IF ${r.pick(['{}', '{0}', '{1}'])} \\notin ${D} THEN 2 ELSE 3`,
    `Cardinality(${D})`, `Cardinality(${D}) + 10`, `IF \\E e \\in ${D} : TRUE THEN 4 ELSE 5`, '0', 'y',
  ];
  const len = 2 + r.int(4);
  const steps = [];
  const start = width + 100;
  steps.push(`  \\/ /\\ x = 0 /\\ x' = ${start} /\\ y' = ${r.pick(uses)}`);
  if (width) steps.push(`  \\/ /\\ x \\in 1..${width} /\\ x' = ${r.pick(['x', `x + ${start + 1000}`])} /\\ y' = ${r.pick(['0', 'y'])}`);
  for (let k = 0; k < len; k++) {
    const look = r.pick(['', '', '', ` /\\ PrintT(<<"at", x, y>>)`, ` /\\ PrintT(ToString(${D}))`, ` /\\ ${D} # {}`, ` /\\ (IF y = 1 THEN TRUE ELSE TLCSet("exit", TRUE))`]);
    if (r.chance(0.25)) {
      // whether the step is taken depends on what an earlier step saw
      steps.push(`  \\/ /\\ x = ${start + k} /\\ y ${r.pick(['=', '#'])} ${r.pick(['0', '1', '2'])}${look} /\\ x' = ${start + k + 1} /\\ y' = ${r.pick(uses)}`);
      steps.push(`  \\/ /\\ x = ${start + k} /\\ x' = ${start + k + 50} /\\ y' = 7`);
    } else {
      steps.push(`  \\/ /\\ x = ${start + k}${look} /\\ x' = ${start + k + 1} /\\ y' = ${r.pick(uses)}`);
    }
  }
  const end = start + len;
  steps.push(`  \\/ /\\ x \\in {${end}, ${end + 49}} /\\ UNCHANGED <<x, y>>`);
  if (width) steps.push(`  \\/ /\\ x > ${start + 999} /\\ UNCHANGED <<x, y>>`);
  L.push('Next ==', ...steps);
  const view = r.chance(0.3);
  if (view) L.push('View == x');
  const inv = [`x # ${r.chance(0.85) ? end : end + 3}`];
  if (r.chance(0.3)) inv.push(`x = ${end - 1} => Cardinality(${D}) ${r.pick(['>=', '<'])} 0`);
  if (r.chance(0.15)) inv.push(`x # ${start + 1} \\/ TLCGet("level") < 100`);
  L.push(`Inv == ${inv.map(i => `(${i})`).join(' /\\ ')}`);
  if (r.chance(0.1)) L.push(`Alias == [x |-> x, y |-> y, lvl |-> TLCGet("level")]`);
  L.push('====');
  const cfg = ['INIT Init', 'NEXT Next', 'INVARIANT Inv'];
  if (L.some(l => l.startsWith('Alias =='))) cfg.push('ALIAS Alias');
  return finish(L, cfg, view, r);
}

// z' = y, where y is a lazy set in one initial state and its elements in another: the step cache finds
// an entry by value, so the second can get the first's successor; ToString(z) then reads which.
function specStepCache(r, name) {
  const [t, elems] = r.pick([
    ['1..3', '{1, 2, 3}'], ['0..1', '{0, 1}'], ['SUBSET {0, 1}', '{{}, {0}, {1}, {0, 1}}'], ['{0, 1} \\X {2}', '{<<0, 2>>, <<1, 2>>}'],
    ['[a : {0, 1}]', '{[a |-> 0], [a |-> 1]}'], ['[{0} -> {1, 2}]', '{(0 :> 1), (0 :> 2)}'], ['2..2', '{2}'],
  ]);
  const width = r.pick([3, 100, 257, 260, 300, 600, 1100]);
  const [i0, i1] = r.shuffle([0, 1]);
  const flag = r.chance(0.5);
  const none = flag ? '0' : r.chance(0.2) ? '0' : '{}';
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', `VARIABLES x, y, z${flag ? ', f' : ''}`];
  const fv = flag ? ' /\\ f = 0' : '';
  L.push('Init ==', `  /\\ x \\in 0..${width}`, `  /\\ y = IF x = ${i0} THEN ${t} ELSE IF x = ${i1} THEN ${elems} ELSE {x + 10}`, `  /\\ z = ${none}${fv}`);
  const empty = flag ? 'f = 0' : `z = ${none}`;
  const full = flag ? 'f = 1' : `z # ${none}`;
  const keepF = (v) => flag ? ` /\\ f' = ${v}` : '';
  const target = r.pick([i0, i1, 2]);
  const str = x => JSON.stringify(x); // (a TLA+ string escapes a backslash as JSON does)
  const look = r.pick([` /\\ ToString(z) = ${str(t)}`, ` /\\ ToString(z) = ${str(elems)}`, ` /\\ ToString(z) # ${str(t)}`, ` /\\ PrintT(z)`, '', ` /\\ \\A e \\in z : TRUE`, ` /\\ (IF ToString(z) = ${str(t)} THEN TRUE ELSE TLCSet("exit", TRUE))`]);
  const steps = [
    `  \\/ /\\ ${empty} /\\ z' = y /\\ x' = x /\\ y' = y${keepF(1)}`,
    `  \\/ /\\ x = ${target} /\\ ${full}${look} /\\ x' = 1000 /\\ y' = ${r.pick(['{}', 'y'])} /\\ z' = ${r.pick(['z', none])}${keepF(1)}`,
  ];
  const len = 1 + r.int(3);
  for (let k = 0; k < len; k++) steps.push(`  \\/ /\\ x = ${1000 + k} /\\ x' = ${1001 + k} /\\ y' = {} /\\ z' = ${r.pick(['z', none, '{9}'])}${keepF(1)}`);
  steps.push(`  \\/ /\\ x # ${target} /\\ x < 1000 /\\ ${full} /\\ UNCHANGED <<x, y, z${flag ? ', f' : ''}>>`);
  steps.push(`  \\/ /\\ x = ${1000 + len} /\\ UNCHANGED <<x, y, z${flag ? ', f' : ''}>>`);
  L.push('Next ==', ...steps);
  if (r.chance(0.2)) L.push(`ActProp == [][x' = 1000 => ToString(z) # "x"]_<<x, y, z${flag ? ', f' : ''}>>`);
  L.push(`Inv == x # ${r.chance(0.85) ? 1000 + len : 999}`);
  const view = r.chance(0.2);
  if (view) L.push(`View == <<x, ${flag ? 'f' : 'Cardinality(y)'}>>`);
  L.push('====');
  const cfg = ['INIT Init', 'NEXT Next', 'INVARIANT Inv'];
  if (L.some(l => l.startsWith('ActProp =='))) cfg.push('PROPERTY ActProp');
  return finish(L, cfg, view, r);
}

// An intersection, difference or union of lazy sets held in a state, tested for membership (with values
// of other types too) after the state may have been spilled and read back, and enumerated or not before.
function specLazyOps(r, name) {
  const [b] = r.pick(BASES);
  const side = () => r.pick([`SUBSET ${b}`, b, '1..2', '{}', `[${b} -> {0, 1}]`, `{e \\in SUBSET ${b} : Cardinality(e) # 1}`, `(${b} \\X {0})`, `SUBSET SUBSET ${b}`]);
  const set = `(${side()}) ${r.pick(['\\cap', '\\cap', '\\', '\\', '\\cup'])} (${side()})`;
  const width = r.pick([0, 3, 1100, 1100, 1500]);
  const val = () => r.pick(['1', '{}', '{0}', '"a"', '<<0>>', '(0 :> 1)', '{{}}']);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', 'VARIABLES x, y'];
  L.push(`Init == x \\in 0..${width} /\\ y = IF x = ${width} THEN ${set} ELSE {}`);
  const tests = [`~(${val()} \\in y)`, `${val()} \\notin y`, `(${val()} \\in y \\/ TRUE)`, `y # {}`, `\\E e \\in y : TRUE`, `Cardinality(y) >= 0`, `ToString(y) # ""`];
  const t1 = r.pick(tests);
  const steps = [`  \\/ /\\ x = ${width} /\\ ${t1} /\\ x' = ${width + 1} /\\ y' = ${r.pick(['{}', 'y'])}`];
  const len = r.int(3);
  for (let k = 0; k < len; k++) steps.push(`  \\/ /\\ x = ${width + 1 + k} /\\ ${r.pick([...tests, 'TRUE'])} /\\ x' = ${width + 2 + k} /\\ y' = ${r.pick(['{}', 'y'])}`);
  if (width) steps.push(`  \\/ /\\ x < ${width} /\\ UNCHANGED <<x, y>>`);
  steps.push(`  \\/ /\\ x = ${width + 1 + len} /\\ UNCHANGED <<x, y>>`);
  L.push('Next ==', ...steps);
  const inv = [r.pick(['TRUE', `x = ${width} => Cardinality(y) >= 0`, `x = ${width} => \\A e \\in y : TRUE`, `x = ${width} => ${r.pick(tests)}`])];
  if (r.chance(0.7)) inv.push(`x # ${width + 1 + len}`);
  L.push(`Inv == ${inv.map(i => `(${i})`).join(' /\\ ')}`);
  const view = r.chance(0.25);
  if (view) L.push('View == x');
  L.push('====');
  return finish(L, ['INIT Init', 'NEXT Next', 'INVARIANT Inv'], view, r);
}

// ---- round 5 ----
// Effects: what a second search would do again (`unrepeatable`), wherever the specification has them, and
// an ALIAS that prints and runs a command, which only the report of a behaviour evaluates.
const sh = tag => `IOExec(<<"sh", "-c", "echo ${tag} >> side.log">>).exitValue`;
function specEffects(r, name) {
  const width = r.pick([0, 3, 20, 1100]);
  const end = width + 2 + r.int(4);
  const where = r.shuffle(['const', 'split', 'sym', 'assume', 'live', 'bound', 'step', 'csv']).slice(0, r.int(3));
  const alias = r.chance(0.6) ? r.pick(['print', 'run', 'both', 'csv']) : '';
  const sym = where.includes('sym');
  const vars = sym ? ['x', 'p'] : ['x'];
  const vt = `<<${vars.join(', ')}>>`;
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, TLC, IOUtils, CSV'];
  if (sym) L.push('CONSTANT P');
  if (where.includes('const')) L.push('CONSTANT C', `MakeC == ${sh('const')}`);
  L.push(`VARIABLES ${vars.join(', ')}`);
  if (where.includes('assume')) L.push(`ASSUME ${sh('assume')} = 0`);
  if (sym) L.push(`Perms == IF ${sh('sym')} = 0 THEN Permutations(P) ELSE {}`);
  L.push(`Init == x \\in 0..${width}${sym ? ' /\\ p \\in P' : ''}`);
  const c = where.includes('const') ? ' + C' : '';
  const step = where.includes('step') ? ` /\\ (x = ${width + 1} => ${sh('step')} = 0)` : '';
  const stutter = r.chance(0.7) ? `\n  \\/ x = ${end} /\\ UNCHANGED ${vt}` : '';
  const move = `x < ${end} /\\ x' = x + 1${c}${sym ? " /\\ p' = p" : ''}${step}`;
  L.push(where.includes('split') ? `Next == \\E i \\in {${sh('split')}} : (${move.replace("x + 1", "x + 1 + i")})${stutter}` : `Next ==\n  \\/ ${move}${stutter}`);
  const fair = r.chance(0.5) ? ` /\\ WF_${vt}(Next)` : '';
  L.push(`Spec == Init /\\ [][Next]_${vt}${fair}`);
  const props = [];
  if (where.includes('live')) props.push(['Live', `<>(x = ${r.pick([end, end + 7])} /\\ ${sh('live')} = ${r.pick([0, 9])})`]);
  if (where.includes('csv')) props.push(['LiveCsv', `<>(x = ${end} /\\ CSVWrite("%s", <<x>>, "side.csv") /\\ x = ${r.pick([end, end + 7])})`]);
  if (where.includes('bound')) props.push(['Bound', `\\E i \\in {${sh('bound')}} : <>(x = ${r.pick([end, end + 7])} + i)`]);
  if (r.chance(0.2)) props.push(['LivePlain', `<>(x = ${r.pick([end, end + 7])})`]);
  for (const [n, d] of props) L.push(`${n} == ${d}`);
  L.push(`Inv == x # ${r.chance(0.6) ? end - r.int(2) : end + 5}`);
  if (alias) {
    const f = { print: 'p |-> PrintT(<<"alias", x>>)', run: `r |-> IF x = ${end - 1} THEN IOExec(<<"sh", "-c", "echo alias >> side.log">>).exitValue ELSE 0`,
      both: `p |-> PrintT(<<"alias", x>>), r |-> IF x = ${end - 1} THEN IOExec(<<"sh", "-c", "echo alias >> side.log">>).exitValue ELSE 0`,
      csv: 'w |-> CSVWrite("alias %s", <<x>>, "side.csv")' }[alias];
    L.push(`Alias == [x |-> x, ${f}]`);
  }
  L.push('====');
  const cfg = [];
  if (sym) cfg.push('CONSTANT P = {p1, p2}', 'SYMMETRY Perms');
  if (where.includes('const')) cfg.push('CONSTANT C <- MakeC');
  cfg.push(props.length ? 'SPECIFICATION Spec' : r.pick(['SPECIFICATION Spec', 'INIT Init\nNEXT Next']));
  for (const [n] of props) cfg.push(`PROPERTY ${n}`);
  cfg.push('INVARIANT Inv');
  if (alias) cfg.push('ALIAS Alias');
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: stutter || r.chance(0.5) ? [] : ['-deadlock'] };
}

// Workers and one worker that disagree: a definition holding a level-reading filter that the initial
// predicate or an invariant uses (each thread evaluates it first at its own level), and z' = y across an
// interval and its elements past the step cache's warm-up, under a temporal property or an invariant.
function specDisagree(r, name) {
  if (r.chance(0.5)) {
    const width = r.pick([10, 20, 300]);
    const lvl = r.pick(['= 0', '= 1', '>= 1', '< 2']);
    const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', 'VARIABLES x, y',
      `D == {e \\in SUBSET {0, 1} : TLCGet("level") ${lvl}}`,
      `Init == x \\in 0..${width} /\\ y = IF x = 0 THEN Cardinality(D) ELSE 0`,
      `Next == x < ${width + 10} /\\ x' = x + 1 /\\ y' = ${r.pick(['y', 'Cardinality(D)'])}`,
      `Inv == (x = ${1 + r.int(width)} => Cardinality(D) ${r.pick(['= 0', '= 4', '>= 1'])}) /\\ (x # ${width + 5 + r.int(10)})`];
    const live = r.chance(0.3);
    if (live) L.push('Spec == Init /\\ [][Next]_<<x, y>>', `Live == <>(Cardinality(D) ${r.pick(['= 4', '= 0'])})`);
    L.push('====');
    const cfg = live ? ['SPECIFICATION Spec', 'INVARIANT Inv', 'PROPERTY Live'] : ['INIT Init', 'NEXT Next', 'INVARIANT Inv'];
    return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: r.chance(0.5) ? [] : ['-deadlock'] };
  }
  const [t, elems] = r.pick([['1..3', '{1, 2, 3}'], ['0..1', '{0, 1}'], ['SUBSET {0}', '{{}, {0}}']]);
  const width = r.pick([300, 600, 1100]);
  const str = x => JSON.stringify(x);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, TLC', 'VARIABLES x, y, z, f',
    'Init ==', `  /\\ x \\in 0..${width}`, `  /\\ y = IF x = 0 THEN ${t} ELSE IF x = 1 THEN ${elems} ELSE {x + 10}`, '  /\\ z = {}', '  /\\ f = 0',
    'Next ==', "  \\/ /\\ f = 0 /\\ z' = y /\\ x' = x /\\ y' = y /\\ f' = 1",
    `  \\/ /\\ x = 1 /\\ f = 1 /\\ ToString(z) = ${str(elems)} /\\ x' = 1000 /\\ y' = y /\\ z' = z /\\ f' = 1`,
    '  \\/ /\\ x = 1000 /\\ UNCHANGED <<x, y, z, f>>',
    '  \\/ /\\ x # 1 /\\ x < 1000 /\\ f = 1 /\\ UNCHANGED <<x, y, z, f>>',
    `  \\/ /\\ x = 1 /\\ f = 1 /\\ ToString(z) # ${str(elems)} /\\ UNCHANGED <<x, y, z, f>>`,
    'Spec == Init /\\ [][Next]_<<x, y, z, f>>'];
  const kind = r.pick(['live', 'live', 'inv']);
  if (kind === 'live') L.push(`Live == ${r.pick(['<>(x # 1000)', '<>(x = 9999)', '[](x = 1000 => <>(x = 2000))', '<>[](x # 1000)'])}`);
  L.push(`Inv == x # ${r.pick([1000, 2000])}`, '====');
  const cfg = kind === 'live' ? ['SPECIFICATION Spec', 'PROPERTY Live'] : ['INIT Init', 'NEXT Next', 'INVARIANT Inv'];
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: [] };
}

// ---- speed 1 ----
// A successor that ends the search (it violates the invariant, or its set fails) or whose set reads a
// count, the level or a register, followed in the same Next by successors whose sets are filters that
// print, run a command, set a register, read the level, a count or a definition that reads the level, fail,
// or enumerate a large set (which a print shows), and sets that evaluate nothing to fingerprint. A filter is
// evaluated when its successor is fingerprinted, in its turn: after the successors before it, their
// invariants and counts, at its own level, and never once the search has ended.
function specPrefetch(r, name) {
  const width = r.pick([0, 0, 3, 20, 300]);
  const ends = r.pick(['violate', 'violate', 'error', 'reads', 'reads', 'none']);
  const lazy = body => `{e \\in SUBSET ${r.pick(['{1}', '{1, 2}', '(1..2)'])} : ${body}}`;
  const reads = ['TLCGet("generated") = 2', 'TLCGet("distinct") = 2', 'TLCGet("level") = 2', 'TLCGet(1) = 0', 'Cardinality(D) = 0'];
  const first = {
    violate: r.pick(['{}', '{9}', lazy('TRUE'), lazy(r.pick(reads)), lazy('TLCSet(1, 7)')]),
    error: r.pick(['Nat', lazy('Cardinality(Nat) = 0')]),
    reads: lazy(r.pick(reads)),
    none: r.pick(['{}', '{{}, {1}}', '1..3']),
  }[ends];
  const later = k => r.pick([
    lazy(`PrintT(<<"S", ${k}>>)`), lazy(`IOExec(<<"sh", "-c", "echo S${k} >> side.log">>).exitValue = 0`), lazy('TLCSet(1, 99)'),
    lazy(r.pick(reads)), lazy(r.pick(reads)), lazy('Cardinality(Nat) = 0'), `{e \\in SUBSET (1..16) : e # {} \\/ PrintT(<<"large", ${k}>>)}`,
    '{x}', '{{}, {1}}', 'SUBSET {1}', '1..3',
  ]);
  const n = 1 + r.int(3);
  // A successor whose set reads the level and is, at the successors' level, an initial state: a worker
  // fingerprints it at that level, finds it seen and keeps the state (a successor holding a filter is
  // otherwise new, and its state goes back to the sequential search, which cannot be sent to a worker);
  // one worker fingerprints it at the parent's level, as 0.4.1's does, and finds a new state.
  const dup = width && r.chance(0.4) ? 1 + r.int(n + 1) : 0;
  const dupSet = `{e \\in SUBSET {1} : TLCGet("level") ${r.pick(['= 2', '# 2'])}}`;
  const init = `x \\in {0}${width ? ` \\cup 100..${99 + width}` : ''} /\\ y = {}`;
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC, IOUtils', 'ASSUME TLCSet(1, 0)', 'VARIABLES x, y',
    dup ? `Init == \\/ (${init})\n        \\/ (x = ${dup} /\\ y = ${r.pick(['{{}, {1}}', '{}'])})` : `Init == ${init}`];
  const steps = [`  \\/ x = 0 /\\ x' = 1 /\\ y' = ${dup === 1 ? dupSet : first}`];
  for (let k = 2; k <= n + 1; k++) steps.push(`  \\/ x = 0 /\\ x' = ${k} /\\ y' = ${dup === k ? dupSet : later(k)}`);
  steps.push(`  \\/ x \\in 1..${n + 1} /\\ x' = x + 10 /\\ y' = ${r.pick(['y', '{}'])}`, '  \\/ x # 0 /\\ UNCHANGED <<x, y>>');
  L.push('Next ==', ...steps);
  const inv = [];
  if (ends === 'violate') inv.push('x # 1');
  if (dup && r.chance(0.7)) inv.push(`x = ${dup} => y = ${r.pick(['{{}, {1}}', '{}'])}`);
  for (let k = 0, m = r.int(3); k < m; k++) {
    const at = 1 + r.int(n + 1);
    inv.push(r.pick([`x = ${at} => y ${r.pick(['=', '#'])} {}`, `x = ${at} => TLCGet(1) ${r.pick(['= 0', '= 7', '= 99'])}`, `x = ${at} => Cardinality(D) ${r.pick(['= 0', '= 2'])}`]));
  }
  L.push(`Inv == ${inv.length ? inv.map(i => `(${i})`).join(' /\\ ') : 'TRUE'}`, '====');
  // a definition that reads the level, where one is used: the workers check invariants themselves, so
  // each caches it at the level where it first evaluates it (the level-reading definitions' race below)
  if (L.some(l => l.includes('Cardinality(D)'))) L.splice(4, 0, 'D == {a \\in SUBSET {1} : TLCGet("level") = 2}');
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: [], workersVerdict: !!dup };
}

// ---- upstream 2, fix 1 ----
// A product, record set or set of functions with an empty factor (or a singleton range) beside a huge base,
// or whose count passes an int, held in a state and printed. TLC counts the factors without enumerating them,
// prints an empty one as {}, fails a count past an int inside another set and prints a product whose count
// passes one at the top as written. A huge base is held out of the VIEW and only printed (0.4.1 would
// enumerate it to fingerprint or compare it).
function specPrintEmpty(r, name) {
  // (a value TLC prints over several lines, a long one, is not printed: big 2 or huge, small 1 or 2)
  const big = r.pick([2, 2, 22, 25, 30]);
  const huge = big >= 16;
  const H = `(SUBSET (1..${big}))`;
  const small = r.pick([1, 2]);
  const shapes = [
    [`${H} \\X {}`, 1], [`{} \\X ${H}`, 1], [`[a : ${H}, b : {}]`, 1], [`${H} \\X (2..1)`, 1], [`SUBSET (${H} \\X {})`, 1],
    [`[${H} \\X {} -> {1, 2}]`, 1], [`[1..2 -> ${H} \\X {}]`, 1], [`<<${H} \\X {}, 1>>`, 1], [`[{} -> ${H}]`, 1], [`{} \\X ${H} \\X {1}`, 1],
    [`[SUBSET (1..${small}) -> {}]`, 1], [`[SUBSET (1..${small}) -> {1}]`, 1], [`(SUBSET (1..${small})) \\X {1}`, 1],
    ['(1..100000) \\X (1..100000) \\X {}', 1], ['[a : 1..100000, b : 1..100000, c : {}]', 1], ['{} \\X (1..100000) \\X (1..100000)', 1],
    [`${H} \\X {1}`, 0], ...(huge ? [[`[${H} -> {1, 2}]`, 0], [`[1..2 -> ${H}]`, 0]] : []),
  ];
  if (r.chance(0.15)) shapes.push([`(SUBSET (1..${r.pick([31, 40])})) \\X {}`, 0], ['((1..100000) \\X (1..100000)) \\X {}', 0], [`[a : SUBSET (1..${r.pick([31, 40])})]`, 0]);
  const [e, cheap] = r.pick(shapes);
  // (a huge base is never enumerated: not by a VIEW, an equality or a quantifier)
  const enumerable = cheap && !huge;
  const n = 1 + r.int(3);
  const str = x => JSON.stringify(x);
  const looks = ['', '', ' /\\ PrintT(<<"y", y>>)', ' /\\ PrintT(ToString(y))', ' /\\ Print(y, TRUE)'];
  if (enumerable) looks.push(' /\\ (y = {} \\/ y # {})', ' /\\ (\\A t \\in y : TRUE)', ' /\\ Cardinality(y) >= 0', ' /\\ PrintT(y = {})');
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', 'VARIABLES x, y', `Init == x = 0 /\\ y = ${e}`];
  const steps = [];
  for (let k = 0; k < n; k++) {
    // which step comes next depends on how y prints
    const next = r.chance(0.4) ? `IF ToString(y) = ${str(r.pick(['{}', '{{}}', '<<{}, 1>>']))} THEN ${k + 1} ELSE ${k + 20}` : `${k + 1}`;
    steps.push(`  \\/ /\\ x = ${k}${r.pick(looks)} /\\ x' = ${next} /\\ y' = ${r.pick(['y', 'y', e])}`);
  }
  steps.push(`  \\/ /\\ x \\in {${n}, ${n + 19}, ${n + 20}} /\\ UNCHANGED <<x, y>>`);
  L.push('Next ==', ...steps, 'View == x', `Inv == x # ${r.pick([n, n, n + 19, n + 5])}`);
  if (r.chance(0.2)) L.push('Alias == [x |-> x, y |-> y]');
  L.push('====');
  const cfg = ['INIT Init', 'NEXT Next', 'INVARIANT Inv'];
  if (huge || r.chance(0.5)) cfg.push('VIEW View');
  if (L.includes('Alias == [x |-> x, y |-> y]')) cfg.push('ALIAS Alias');
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: [], printed: true };
}

// A print that fails on one part (a set TLC cannot count, a filter that fails) beside parts that print, run a
// command, set a register or call ToString themselves: ToString, Print and PrintT fail with the first error,
// evaluate nothing after it, and run nothing twice, and a print inside a filter leaves the outer one's error.
function specPrintError(r, name) {
  const fails = ['Nat', 'Nat \\cup {1}', 'SUBSET Nat', '[a : Nat]', '{e \\in SUBSET {1} : 1 = "boom"}',
    '{e \\in SUBSET {1} : PrintT("F") /\\ 1 = "boom"}',
    '{e \\in SUBSET {1} : TLCSet(1, TLCGet(1) + 1) /\\ IF TLCGet(1) = 1 THEN 1 = "boom" ELSE ToString(e) # ""}'];
  const goods = ['{e \\in SUBSET {1} : ToString(e) # ""}', '{e \\in SUBSET {1} : PrintT("P") /\\ TRUE}', '{e \\in SUBSET {1} : TLCSet(2, TLCGet(2) + 1)}',
    '{1, 2}', '1..3', '{e \\in SUBSET {1, 2} : PrintT(ToString(e)) /\\ Cardinality(e) # 1}'];
  const bad = r.pick(fails), good = r.pick(goods);
  const [a, b] = r.chance(0.6) ? [bad, good] : [good, bad];
  const c = r.pick([`<<${a}, ${b}>>`, `(${a}) \\X (${b})`, `[${a} -> ${b}]`, `[p : ${a}, q : ${b}]`, `SUBSET (${bad})`, `<<${a}, <<${b}, ${good}>>>>`, bad]);
  const print = r.pick([`PrintT(ToString(${c}))`, `PrintT(<<">>", ToString(${c})>>)`, `Print(${c}, TRUE)`, `PrintT(${c})`, `ToString(${c}) # ""`]);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, Sequences, TLC', 'ASSUME TLCSet(1, 0) /\\ TLCSet(2, 0)', 'VARIABLES x'];
  const at = r.pick(['assume', 'step', 'step', 'inv']);
  if (at === 'assume') L.push(`ASSUME ${print}`);
  const n = 1 + r.int(3);
  const k = r.int(n);
  L.push(`Init == x = 0`, `Next == x < ${n} /\\ x' = x + 1${at === 'step' ? ` /\\ (x = ${k} => ${print})` : ''}${r.chance(0.3) ? ' /\\ PrintT(<<"step", x, TLCGet(2)>>)' : ''}`);
  L.push(`Inv == ${at === 'inv' ? `x = ${k + 1} => ${print}` : `x # ${r.pick([n, n + 1])}`}`, '====');
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: ['-deadlock'], printed: true };
}

// A set filter inside SUBSET, a product, a record set or a set of functions, assigned under a VIEW that leaves
// it out: the filter is enumerated when assigned (its states change once the enumeration moves on); the set
// around it, which can be too large to enumerate, is not, as neither TLC nor 0.4.1 enumerate it here.
function specSettleView(r, name) {
  const big = r.pick([3, 20, 25]);
  const H = `(SUBSET (1..${big}))`;
  const F = r.pick(['{a \\in SUBSET {1} : x = 0}', '{a \\in SUBSET {1, 2} : Cardinality(a) # x}', `{a \\in SUBSET (1..${r.pick([5, 6, 7])}) : x = 0}`, '{a \\in (1..3) \\X {0} : a[1] > x}']);
  const outer = r.pick([`${H} \\X ${F}`, `${F} \\X ${H}`, `SUBSET ${F}`, `[p : ${H}, q : ${F}]`, `[${H} -> ${F}]`, `<<${H} \\X SUBSET ${F}, ${F}>>`, `[f : SUBSET ${F}]`]);
  const n = 1 + r.int(3);
  const look = r.pick(['', '', ' /\\ PrintT(<<"y", x>>)', ` /\\ ToString(y) # ""`]);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', 'VARIABLES x, y', 'View == x', 'Init == x = 0 /\\ y = {}', 'Next ==',
    `  \\/ /\\ x = 0 /\\ x' = 1 /\\ y' = ${outer}`,
    `  \\/ /\\ x \\in 1..${n} /\\ x' = x + 1 /\\ y' = y${big < 16 ? look : ''}`,
    `  \\/ /\\ x = ${n + 1} /\\ UNCHANGED <<x, y>>`,
    `Inv == x # ${r.pick([n + 1, n + 5])}`, '===='];
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\nVIEW View\n', flags: [] };
}

// \in and BagIn of a variable that holds a set in one state and a tuple, record, function or bag in another:
// the step cache must not answer the second from the first (the evaluation fails there), so the output is
// the same with the cache off and given to every unit (`cacheOracle`).
function specMemberKind(r, name) {
  // (a bag's counts are positive numbers: TLC fails BagIn of a function into anything else)
  const [set, others, bags, e] = r.pick([
    ['{1, 2}', ['<<10, 20>>', '<<1>>', '(1 :> 5)', '[a |-> 1]'], ['<<10, 20>>', '<<1>>', '(1 :> 5)'], '1'],
    ['{"a", "b"}', ['[a |-> 10]', '[a |-> 1, b |-> 2]', '("a" :> 1)', '<<"a">>'], ['[a |-> 10]', '[a |-> 1, b |-> 2]', '("a" :> 1)'], '"a"'],
    ['{0, 1}', ['(0 :> 10)', '(0 :> 1 @@ 1 :> 2)', '<<0>>'], ['(0 :> 10)', '(0 :> 1 @@ 1 :> 2)'], '0'],
    ['{<<1, 2>>}', ['(<<1, 2>> :> 1)', '<<<<1, 2>>>>'], ['(<<1, 2>> :> 1)'], '<<1, 2>>'],
  ]);
  const bag = r.chance(0.35);
  const other = r.pick(bag ? bags : others);
  const read = bag ? `BagIn(${e}, x)` : r.pick([`${e} \\in x`, `${e} \\notin x`, `~(${e} \\in x)`]);
  // the value the operation takes first, so that the step cache holds its answer for the other
  const first = r.chance(0.75) === bag ? [other, set] : [set, other];
  const width = r.pick([0, 0, 3, 30]);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, Bags, TLC', 'VARIABLES x, y, w',
    `Init == (x = ${first[0]} \\/ x = ${first[1]}) /\\ y = 0 /\\ w \\in 0..${width}`,
    `Next == IF ${read} THEN y' = 1 /\\ UNCHANGED <<x, w>> ELSE UNCHANGED <<x, y, w>>`,
    `Inv == y < ${r.pick([1, 2])}`, '===='];
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: ['-deadlock'], cacheOracle: true };
}

// ---- upstream 2, fix 2 ----
// A product, record set or set of functions with an empty factor beside one TLC cannot count or enumerate
// (Nat, a set of functions over Nat, Seq), one whose count passes an int, one that fails, or one with an effect
// (a register, a print), enumerated by a quantifier or an equality, counted by Cardinality, or printed. TLC
// takes each factor's first element in turn and stops at one with none, counts every part before it prints
// or answers Cardinality, and builds a domain before its range: nothing is answered from how the set is
// written. A huge base is only ever a factor before the empty one (TLC builds a domain whole).
function specEmptyFactor(r, name) {
  const empty = r.pick(['{}', '(2..1)', '[{1} -> {}]', '{a \\in {1, 2} : FALSE}']);
  const odd = r.pick(['Nat', 'Nat', '[Nat -> {1}]', '[a : Nat]', 'Seq({1})', 'SUBSET Nat', '(SUBSET (1..31))', '((1..100000) \\X (1..100000))',
    `(SUBSET (1..${r.pick([3, 20, 25])}))`, '{a \\in SUBSET {1} : 1 = "boom"}', '{a \\in SUBSET {1} : PrintT("E") /\\ TRUE}',
    '{a \\in SUBSET {1} : TLCSet(1, 42)}', '{a \\in SUBSET {1, 2} : PrintT(<<"E", a>>) /\\ a # {1}}']);
  const huge = /SUBSET \(1\.\.(2[05]|31)\)|100000/.test(odd);
  const [p, q] = r.chance(0.5) ? [odd, empty] : [empty, odd];
  const shapes = [`(${p}) \\X (${q})`, `[f : ${p}, g : ${q}]`, `((${p}) \\X (${q})) \\X {1}`, `{1} \\X ((${p}) \\X (${q}))`, `[h : (${p}) \\X (${q}), k : {1}]`,
    `SUBSET ((${p}) \\X (${q}))`, `[{1} -> (${p}) \\X (${q})]`, `[{} -> ${odd}]`];
  // (a set of functions on a huge domain is built by TLC's enumerator: only a small one is a domain)
  if (!huge) shapes.push(`[${odd} -> ${empty}]`, `[(${p}) \\X (${q}) -> {1}]`, `SUBSET [${odd} -> ${empty}]`, `[(${p}) \\X (${q}) -> ${odd}]`);
  const sh = r.pick(shapes);
  const use = r.pick([`\\A t \\in ${sh} : FALSE`, `\\E t \\in ${sh} : TRUE`, `${sh} = {}`, `${sh} # {}`, `Cardinality(${sh}) = 0`, `Cardinality(${sh}) >= 0`,
    `ToString(${sh}) # ""`, `PrintT(${sh})`, `PrintT(<<"S", ${sh}>>)`]);
  const at = r.pick(['assume', 'init', 'step', 'step', 'inv']);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, Sequences, TLC', 'ASSUME TLCSet(1, 0)', 'VARIABLE x'];
  if (at === 'assume') L.push(`ASSUME ${use}`);
  L.push(`Init == x = 0${at === 'init' ? ` /\\ (${use} \\/ TRUE)` : ''}`);
  // (a step reads the register a filter may set: it is the verdict's)
  L.push('Next ==', `  \\/ x < 2 /\\ x' = x + 1${at === 'step' ? ` /\\ (x = 1 => (${use} \\/ x = 1))` : ''}`, `  \\/ x = 2 /\\ TLCGet(1) = 42 /\\ x' = 42`);
  L.push(`Inv == x # 42${at === 'inv' ? ` /\\ (x = 1 => (${use} \\/ x = 1))` : ''}`, '====');
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: ['-deadlock'] };
}

// A VIEW, a SYMMETRY, a CONSTRAINT or an action property, with a VIEW that reads TLCGet("level") directly or
// through a filter (and prints it): each state is fingerprinted at its own level, so one worker gives 0.4.1's
// output and 3 workers one worker's verdict.
function specLevelView(r, name) {
  const k = 1 + r.int(3);
  const read = r.pick([`TLCGet("level") = ${k}`, `TLCGet("level") < ${k + 1}`, `{a \\in SUBSET {1} : TLCGet("level") = ${k}} = {}`,
    `{a \\in SUBSET {1} : TLCGet("level") # ${k}} = {}`]);
  const n = 2 + r.int(3);
  const bad = 1 + r.int(n);
  const check = r.pick(['inv', 'inv', 'action', 'sym', 'constraint', 'none']);
  const print = r.chance(0.25);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, TLC'];
  if (check === 'sym') L.push('CONSTANTS A, B', 'Perms == Permutations({A, B})');
  L.push('VARIABLE x', `View == ${print ? 'IF PrintT(<<"V", x, TLCGet("level")>>) THEN ' : ''}IF ${read} THEN ${r.pick(['100', '<<x, 100>>', '1000'])} ELSE x${print ? ' ELSE x' : ''}`,
    `Init == x ${r.chance(0.8) ? '= 0' : '\\in {0, 1}'}`, `Next == x < ${n} /\\ x' = x + 1`, `Inv == x # ${bad}`, `P == [][x' # ${bad}]_x`, `Constraint == x < ${n - r.int(2)}`, '====');
  const cfg = ['INIT Init', 'NEXT Next', 'VIEW View'];
  if (check === 'inv' || check === 'sym') cfg.push('INVARIANT Inv');
  if (check === 'action') cfg.push('PROPERTY P');
  if (check === 'sym') cfg.push('CONSTANTS', 'A = A', 'B = B', 'SYMMETRY Perms');
  if (check === 'constraint') cfg.push('CONSTRAINT Constraint', 'INVARIANT Inv');
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags: ['-deadlock'], workersVerdict: true };
}

// A filter taken out of a set (\) or a bag ((-)) by a step the step cache records as a change: it is only
// compared with the elements there, as the evaluation with the cache off and TLC do, so a huge one taken out of
// an empty set is never enumerated (run in 3 GB of address space, a GB of it the search's stack). A small one is taken out of a set that holds
// sets, and compared. The output must be the same with the step cache off and given to every unit.
function specDeltaRemoval(r, name) {
  const bag = r.chance(0.4);
  const huge = r.chance(0.6);
  const none = bag ? 'EmptyBag' : '{}';
  const pred = r.pick([`x = ${none}`, 'TRUE', 'y > 1', 'Cardinality(a) # 1']);
  const F = `{a \\in SUBSET ${huge ? '(1..25)' : '{1, 2}'} : ${pred}}`;
  const out = bag ? `x (-) SetToBag({${F}})` : `x \\ {${F}}`;
  const add = bag ? 'x (+) SetToBag({{1}})' : `x \\cup {${r.pick(['{1}', '{}', '{1, 2}'])}}`;
  const width = 1 + r.int(5);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, Bags, TLC', 'VARIABLES x, y', `Init == x = ${none} /\\ y \\in 1..${width}`, 'Next =='];
  L.push(`  \\/ y' = y /\\ x' = ${out}`);
  if (!huge) L.push(`  \\/ y' = y /\\ ${bag ? 'BagCardinality(x)' : 'Cardinality(x)'} < 2 /\\ x' = ${add}`);
  L.push(`Inv == ${r.pick(['TRUE', bag ? 'BagCardinality(x) < 2' : 'Cardinality(x) < 2'])}`, '====');
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: [], cacheOracle: true, limit: huge ? 3000000 : 0 };
}

// A filter that prints or runs a command and fails, nested under SUBSET, \cup, \cap, \, UNION, a product or a
// record set, printed where a print fails nowhere: the message of a failed equality, the behaviour of a state
// whose fingerprint failed (also with -json), an ALIAS, a dot graph of a state the VIEW leaves it out of.
// Each filter runs once (`once`: the ALIAS's once for each state it is built in), and the rest is 0.4.1's but
// for printed values.
function specPrintFailed(r, name) {
  const exec = r.chance(0.4);
  const eff = exec ? sh('T') + ' = 0' : 'PrintT("T")';
  const F = `{a \\in SUBSET {1} : ${eff} /\\ 1 = "boom"}`;
  const wrap = r.pick(['SUBSET F', 'SUBSET SUBSET F', 'SUBSET SUBSET SUBSET F', 'F \\cup {1}', 'SUBSET (F \\cup {{}})', '(SUBSET F) \\X {1}', '[p : SUBSET F]',
    'UNION {F, {1}}', 'SUBSET (F \\cap {{}})', 'SUBSET ({{}} \\ F)', '{1} \\cup (SUBSET F)', 'SUBSET ((SUBSET F) \\cup {1})', '[{1} -> SUBSET F]']).replaceAll('F', `(${F})`);
  const where = r.pick(['message', 'state', 'state', 'alias', 'json', 'dot']);
  const L = [`---- MODULE ${name} ----`, `EXTENDS Naturals, TLC${exec ? ', IOUtils' : ''}`, 'VARIABLES x, y'];
  const cfg = ['INIT Init', 'NEXT Next'];
  let flags = ['-deadlock'];
  if (where === 'message') L.push(`ASSUME ${r.pick(['1', '"s"', '<<1>>'])} = ${wrap}`);
  if (where === 'dot') {
    L.push('View == x', `Init == x = 0 /\\ y = ${wrap}`, "Next == x < 2 /\\ x' = x + 1 /\\ y' = y");
    cfg.push('VIEW View');
    flags = ['-dump', 'dot', 'g.dot', '-deadlock'];
  } else if (where === 'alias') {
    L.push('Init == x = 0 /\\ y = 0', "Next == x < 3 /\\ x' = x + 1 /\\ y' = y", `Inv == x # ${1 + r.int(3)}`, `Alias == [x |-> x, y |-> ${wrap}]`);
    cfg.push('INVARIANT Inv', 'ALIAS Alias');
  } else {
    L.push('Init == x = 0 /\\ y = {}', `Next == \\/ x = 0 /\\ x' = 1 /\\ y' = ${where === 'message' ? '{}' : wrap}`, '        \\/ x # 0 /\\ UNCHANGED <<x, y>>');
    if (where === 'json') flags = ['-json', '-deadlock'];
  }
  L.push('====');
  return { tla: L.join('\n') + '\n', cfg: cfg.join('\n') + '\n', flags, once: { tag: 'T', perState: where === 'alias' } };
}

// ---- upstream 3, fix 1 ----
// TLC 1.7.4 refuses a set of more than 1,000,000 elements where it builds one a ValueVec at a time, as each element
// joins: a set of tuples, records or functions, a filter, a lazy union (each side's elements, duplicates too),
// intersection, difference or UNION it builds to fingerprint a state, compare a set or count it (Cardinality), the
// domain of a set of functions and the base of SUBSET it enumerates, \cup of an interval, and UNION of explicit sets
// (each element once). It never builds an interval or SUBSET S that way, and \E builds nothing. Near and past the
// bound (`setBound`), built through each of these, beside an empty factor and a filter that prints, fails or sets a
// register: 0.4.1 has no bound, so the verdict, the counts and what is printed are TLC's (`tlcVerdict`), in every mode.
const BOUND_SETS = [
  // [text, more than 1,000,000 elements where TLC builds it]
  ['((1..1000) \\X (1..1000))', false], ['((1..1000) \\X (1..1001))', true], ['((1..999) \\X (1..1001))', false],
  ['((1..100) \\X (1..100) \\X (1..100))', false], ['((1..100) \\X (1..100) \\X (1..101))', true],
  ['[a : 1..1000, b : 1..1000]', false], ['[a : 1..1000, b : 1..1001]', true],
  ['[1..19 -> BOOLEAN]', false], ['[1..20 -> BOOLEAN]', true], ['[1..2 -> 1..1000]', false], ['[1..2 -> 1..1001]', true],
  ['[1..3 -> 1..100]', false], ['[1..3 -> 1..101]', true],
  ['{s \\in SUBSET (1..20) : TRUE}', true], ['{s \\in SUBSET (1..20) : 1 \\in s}', false], ['{s \\in SUBSET (1..20) : Cardinality(s) # 10}', false],
  ['((SUBSET (1..19)) \\cup (SUBSET (1..19)))', true], ['((SUBSET (1..19)) \\cup {{}})', false], ['((1..1000000) \\cup {0})', true],
  ['((1..1000000) \\cup {1})', false], ['((1..1000001) \\cup {})', true], ['({} \\cup (1..1000001))', false],
  ['((SUBSET (1..20)) \\ {{}})', true], ['((SUBSET (1..20)) \\ (SUBSET (1..19)))', false], ['((SUBSET (1..20)) \\cap (SUBSET (2..20)))', false],
  ['UNION {SUBSET (1..19), SUBSET (2..20)}', true], ['UNION {SUBSET (1..19), SUBSET (1..19)}', false],
  ['UNION {1..600000, 600001..1000001}', true], ['UNION {{i \\in 1..1002 : i # k} : k \\in 1..1002}', false],
  ['{i % 2 : i \\in 1..1000001}', true], ['{i % 2 : i \\in 1..1000000}', false],
  ['[{s \\in SUBSET (1..20) : TRUE} -> {1}]', true], ['SUBSET {s \\in SUBSET (1..20) : TRUE}', true],
];
const FILTERS = ['{e \\in SUBSET {1} : PrintT(<<"F", e>>)}', '{e \\in SUBSET {1} : 1 = "boom"}', '{e \\in SUBSET {1} : TLCSet(1, 42)}',
  '{e \\in SUBSET {1, 2} : PrintT(<<"G", e>>) /\\ e # {1}}'];
function specSetBound(r, name) {
  const [big] = r.pick(BOUND_SETS);
  const empty = r.pick(['{}', '(2..1)', '{a \\in {1, 2} : FALSE}']);
  const f = r.pick(FILTERS);
  // the set alone, or beside an empty factor and a filter, in some order (an empty factor before the set leaves it
  // unbuilt; a filter before the empty factor is evaluated, after it never)
  const S = r.pick([big, big, `(${f}) \\X (${empty}) \\X ${big}`, `${big} \\X (${empty}) \\X (${f})`, `(${empty}) \\X ${big}`,
    `[p : ${f}, q : ${empty}, s : ${big}]`, `[{} -> ${big}]`, `[(${empty}) -> (${f})]`, `{${big}, {}}`, `(${f}) \\X ${big}`]);
  // held in a state (z), or a test whose answer the verdict shows (y = 3 violates the invariant)
  const test = r.pick([null, null, `Cardinality(${S}) > 0`, `(${S}) = {}`, `(${S}) # {1}`, `\\E e \\in ${S} : TRUE`, `(${S}) = (${S})`, `{${S}} = {{}}`]);
  const at = r.pick(['init', 'step', 'step', 'inv']);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', 'ASSUME TLCSet(1, 0)', 'VARIABLES x, y, z'];
  L.push(`Init == x = 0 /\\ ${at === 'init' ? (test ? `y = (IF ${test} THEN 3 ELSE 4) /\\ z = 0` : `y = 0 /\\ z = ${S}`) : 'y = 0 /\\ z = 0'}`);
  L.push('Next ==', "  \\/ x = 0 /\\ x' = 1 /\\ UNCHANGED <<y, z>>",
    at === 'step' ? (test ? `  \\/ x = 1 /\\ x' = 2 /\\ y' = (IF ${test} THEN 3 ELSE 4) /\\ UNCHANGED z` : `  \\/ x = 1 /\\ x' = 2 /\\ z' = ${S} /\\ UNCHANGED y`)
      : "  \\/ x = 1 /\\ x' = 2 /\\ UNCHANGED <<y, z>>",
    "  \\/ x = 2 /\\ TLCGet(1) = 42 /\\ x' = 42 /\\ UNCHANGED <<y, z>>");
  L.push(`Inv == x # 42 /\\ y # 3${at === 'inv' ? ` /\\ (x # 1 \\/ ${test ? `~(${test})` : `(${S}) # {}`})` : ''}`, '====');
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: ['-deadlock'], tlcVerdict: true, printed: true, limit: 4000000 };
}
// Two sets of the same kind compared (`lazyEq`): TLC 1.7.4 compares two sets of tuples or of records by whether
// each is empty (each factor's first element in turn), then factor by factor, and two sets of functions by their
// domains, then their ranges, building neither; parts that differ answer FALSE, even where both sets are empty
// ([{} -> {1}] # [{} -> {2}]). Parts huge, empty, failing, printing, setting a register or not enumerable.
const EQ_PARTS = ['{}', '(2..1)', '{1}', '{1, 2}', '{2, 1}', '(1..2)', 'BOOLEAN', '(1..20)', '(1..21)', '(1..10000)', '(1..10001)', 'Nat',
  '{e \\in SUBSET {1} : PrintT(<<"P", e>>)}', '{e \\in SUBSET {1} : 1 = "boom"}', '{e \\in SUBSET {1} : TLCSet(1, 42)}', '(SUBSET (1..3))'];
function specLazyEq(r, name) {
  const part = () => r.pick(EQ_PARTS);
  const kind = r.pick(['cross', 'cross3', 'rec', 'fcn']);
  const one = () => {
    switch (kind) {
      case 'cross': return `(${part()} \\X ${part()})`;
      case 'cross3': return r.chance(0.5) ? `(${part()} \\X ${part()} \\X ${part()})` : `(${part()} \\X ${part()})`;
      case 'rec': return `[${r.pick(['a', 'b'])} : ${part()}, c : ${part()}]`;
      default: return `[${part()} -> ${part()}]`;
    }
  };
  const [S, T] = [one(), one()];
  const cmp = r.pick([`${S} = ${T}`, `${S} # ${T}`, `{${S}} = {${T}}`]);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, TLC', 'ASSUME TLCSet(1, 0)', 'VARIABLE x', 'Init == x = 0',
    `Next == \\/ x = 0 /\\ x' = (IF ${cmp} THEN 1 ELSE 2)`, `        \\/ x # 0 /\\ x' = (IF TLCGet(1) = 42 THEN 42 ELSE x)`,
    `Inv == x # ${r.pick([1, 2])} /\\ x # 42`, '===='];
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: ['-deadlock'], tlcVerdict: true, printed: true, limit: 4000000 };
}
// A step that adds elements to a set of 999,999 or 1,000,000, the step cache warm from small sets first
// (`boundCache`): TLC 1.7.4's union fails at the 1,000,001st element, and a change the step cache records must fail
// where building the set does, with the cache off, as it is and given to every unit, at one worker and three. An
// initial state that equals the large set's successor (an interval holds 1,000,001 numbers unbounded) makes that
// successor seen already, so a cache hit that tells its fingerprint from the change need never build it.
function specBoundCache(r, name) {
  const n = r.pick([999999, 1000000, 1000000]);
  const big = r.pick([`{i \\in 1..${n} : TRUE}`, `{i \\in 1..${n} : TRUE} \\cup {}`]);
  const small = 200;
  // [step, a set its successor from the large set equals]
  const [step, seen] = r.pick([[`x \\cup {${n + 1}}`, `1..${n + 1}`], [`(x \\cup {${n + 1}}) \\ {${n + 1}}`, big],
    [`(x \\cup {${n + 1}, ${n + 2}}) \\ {${n + 2}}`, `1..${n + 1}`], [`x \\cup {1}`, big], [`x \\cup {${n + 1}, 1}`, `1..${n + 1}`]]);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals', 'VARIABLES x, y', 'Init ==', `  \\/ (\\E k \\in 1..${small} : x = {k} /\\ y = 1)`,
    `  \\/ (x = ${big} /\\ y = 1)`, ...(r.chance(0.8) ? [`  \\/ (x = ${seen} /\\ y = 0)`] : []),
    'Next ==', `  \\/ (y = 1 /\\ x' = ${step} /\\ y' = 0)`, '  \\/ (y = 0 /\\ UNCHANGED <<x, y>>)', '===='];
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\n', flags: [], tlcVerdict: true, cacheOracle: true, limit: 4000000 };
}

// ---- upstream 3, fix 2 ----
// Where TLC 1.7.4 holds a set lazily and builds it with its duplicates, held to TLC's verdict in every mode
// (`tlcVerdict`). The sets, each [text, sides and sizes]:
// - UNION of a set that is not an explicit set, or one of whose elements is not (`unionLazy`): UnionValue.union
//   combines only `val instanceof SetEnumValue` whose elements are all SetEnumValues, else it keeps a UnionValue
//   whose toSetEnum adds every element of every set, duplicates too. SUBSET (1..16)'s subsets hold 524,288
//   elements, SUBSET (1..17)'s 1,114,112, with 16 and 17 distinct.
const UNION_SETS = ['UNION (SUBSET (1..16))', 'UNION (SUBSET (1..17))', 'UNION {s \\in SUBSET (1..17) : TRUE}', 'UNION {s \\in SUBSET (1..17) : 1 \\in s}',
  'UNION ((SUBSET (1..16)) \\cup {{}})', 'UNION ((SUBSET (1..17)) \\cup {{}})', 'UNION ((SUBSET (1..16)) \\cup (SUBSET (2..17)))',
  'UNION {SUBSET (1..19), {{}}}', 'UNION {{s} : s \\in SUBSET (1..19)}', 'UNION {{i \\in 1..1002 : i # k} : k \\in 1..1002}',
  'UNION ((SUBSET (1..17)) \\ {{}})', 'UNION {s \\in SUBSET (1..17) : PrintT(<<"U", Cardinality(s)>>) /\\ Cardinality(s) = 17}'];
function specUnionLazy(r, name) {
  const S = r.pick(UNION_SETS);
  const use = r.pick(['held', 'held', 'count', 'eq', 'exists', 'member', 'inSet']);
  const test = { count: `Cardinality(${S}) > 0`, eq: `(${S}) = {}`, exists: `\\E e \\in ${S} : e = 1`, member: `17 \\in ${S}`, inSet: `{${S}} = {{}}` }[use];
  const at = r.pick(['init', 'step', 'inv']);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, TLC', 'VARIABLES x, y'];
  if (use === 'held') L.push(`Init == x = 0 /\\ y = ${at === 'init' ? S : '0'}`, `Next == \\/ x = 0 /\\ x' = 1 /\\ y' = ${at === 'init' ? 'y' : S}`, "        \\/ x = 1 /\\ UNCHANGED <<x, y>>", 'Inv == TRUE');
  else L.push(`Init == x = 0 /\\ y = ${at === 'init' ? `(IF ${test} THEN 3 ELSE 4)` : '0'}`, `Next == \\/ x = 0 /\\ x' = 1 /\\ y' = ${at === 'step' ? `(IF ${test} THEN 3 ELSE 4)` : 'y'}`,
    "        \\/ x = 1 /\\ UNCHANGED <<x, y>>", `Inv == y # 3${at === 'inv' ? ` /\\ (x = 0 \\/ ~(${test}))` : ''}`);
  L.push('====');
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: [], tlcVerdict: true, printed: true, limit: 4000000 };
}
// - Operators this build has built in that TLC evaluates as TLA+ comprehensions, adding each value, duplicates too:
//   Bags!SubBag (Bags.tla, which TLC does not override), near and past 1,000,000 subbags (`bagRange`), and
//   Functions!Range and SequencesExt!ToSet (`{f[x] : x \in DOMAIN f}`, no Java override in CommunityModules) of a
//   function of 999,999 to 1,000,001 values (`rangeToSet`). TLC 1.7.4 takes 29 to 34 minutes on one of those, where the
//   operator is applied in a step (in an invariant it takes seconds), so that family is drawn only when --families
//   names it, and TLC gets 50 minutes on each of its specifications.
function specBagRange(r, name) {
  const [m1, m2] = r.pick([[999, 999], [999, 1000], [1000, 1000], [1, 999999], [1, 499999], [1, 500000], [99, 9999], [99, 10000]]);
  return bagSpec(r, name, `SubBag([a |-> ${m1}, b |-> ${m2}])`, '');
}
function specRangeToSet(r, name) {
  const n = r.pick([999999, 1000000, 1000001]);
  const e = r.pick(['1', 'i', 'i % 2']);
  // (the function a definition, which TLC evaluates once: written in place as the operator's argument, TLC evaluates
  // it again wherever the operator's body names it, and held in a state it would print it in each behaviour)
  return { ...bagSpec(r, name, r.pick(['Range(F)', 'ToSet(F)']), `F == [i \\in 1..${n} |-> ${e}]`), tlcSeconds: 3000 };
}
function bagSpec(r, name, S, def) {
  const test = r.pick([null, `Cardinality(${S}) > 0`, `(${S}) = {}`, `\\E e \\in ${S} : FALSE`]);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets, Bags, Functions, SequencesExt', 'VARIABLES x, y', ...(def ? [def] : []),
    'Init == x = 0 /\\ y = 0', `Next == \\/ x = 0 /\\ x' = 1 /\\ y' = ${test ? `(IF ${test} THEN 3 ELSE 4)` : S}`,
    '        \\/ x # 0 /\\ UNCHANGED <<x, y>>', `Inv == ${test ? 'y # 3' : 'TRUE'}`, '===='];
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: [], tlcVerdict: true, printed: true, limit: 4000000 };
}
// - A lazy \cup or UNION with duplicates (600,000 tuples or numbers, 300,000 distinct) reused inside a larger one
//   (`cachedLazy`): TLC converts it and keeps what it built (`convertAndCache`) when it counts it, fingerprints a state
//   holding it or compares it on the left, after which its enumerator gives the 300,000 distinct elements (`return
//   this.cupSet.elements()`); an enumeration (\E) converts nothing. The larger set adds 500,000 more: 800,000 built
//   from a converted one, 1,100,000 otherwise. Also the set compared with itself (no identity shortcut in TLC).
function specCachedLazy(r, name) {
  const S = r.pick(['((1..300) \\X (1..1000)) \\cup ((1..300) \\X (1..1000))', 'UNION {1..300000, 2..300001}', 'UNION {(1..300) \\X (1..1000), (1..300) \\X (1..1000)}',
    '((1..300) \\X (1..1000)) \\cup ((1..299) \\X (1..1000))']);
  const T = /UNION \{1\.\./.test(S) ? '500000..1000000' : '((1..500) \\X (1..1000))';
  const big = r.pick([`(S \\cup ${T})`, `UNION {S, ${T}}`, `(${T} \\cup S)`, `(S \\cup S)`]);
  const first = r.pick(['Cardinality(S) > 0', '\\E e \\in S : TRUE', 'S = S', 'S # {}', '{S, S} # {}', 'TRUE']);
  const where = r.pick(['let', 'state', 'state']);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets', 'VARIABLES x, y'];
  if (where === 'let') L.push('Init == x = 0 /\\ y = 0', "Next == x' = x /\\ y' = y", `Inv == LET S == ${S} IN (${first}) /\\ Cardinality(${big}) > 0`);
  else L.push(`Init == x = ${S} /\\ y = 0`, `Next == \\/ y = 0 /\\ (LET S == x IN (${first}) /\\ x' = ${big}) /\\ y' = 1`, '        \\/ y = 1 /\\ UNCHANGED <<x, y>>', 'Inv == TRUE');
  L.push('====');
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: [], tlcVerdict: true, printed: true, limit: 4000000 };
}
// - A product, record set or set of functions whose factor or range is itself a product of up to 100,000,000 tuples,
//   built by a step (`hugeFactor`): TLC's enumerator walks the factor without building it and fails at the
//   1,000,001st element of the outer set, so this build must fail there too, in 3 GB of address space.
function specHugeFactor(r, name) {
  const [a, b] = r.pick([[999, 1001], [1000, 1000], [1000, 1001], [1000, 49999], [10000, 10000]]);
  const F = `((1..${a}) \\X (1..${b}))`;
  const S = r.pick([`${F} \\X {1}`, `{1} \\X ${F}`, `[p : ${F}]`, `[q : {1}, p : ${F}]`, `[{1} -> ${F}]`, `${F} \\X (2..1)`, `(2..1) \\X ${F}`, `[{} -> ${F}]`]);
  const use = r.pick(['held', 'count', 'exists']);
  const L = [`---- MODULE ${name} ----`, 'EXTENDS Naturals, FiniteSets', 'VARIABLES x, y', 'Init == x = 0 /\\ y = 0',
    `Next == \\/ x = 0 /\\ x' = 1 /\\ y' = ${use === 'held' ? S : use === 'count' ? `Cardinality(${S})` : `(IF \\E e \\in ${S} : TRUE THEN 3 ELSE 4)`}`,
    '        \\/ x = 1 /\\ UNCHANGED <<x, y>>', 'Inv == TRUE', '===='];
  return { tla: L.join('\n') + '\n', cfg: 'INIT Init\nNEXT Next\nINVARIANT Inv\n', flags: [], tlcVerdict: true, printed: true, limit: 3000000 };
}

const FAMILIES = { views: [4, specViews], levelDef: [2, specLevelDef], stepCache: [2, specStepCache], lazyOps: [2, specLazyOps], effects: [2, specEffects],
  disagree: [2, specDisagree], prefetch: [2, specPrefetch], printEmpty: [2, specPrintEmpty], printError: [2, specPrintError], settleView: [2, specSettleView],
  memberKind: [2, specMemberKind], emptyFactor: [2, specEmptyFactor], levelView: [2, specLevelView], deltaRemoval: [2, specDeltaRemoval],
  printFailed: [2, specPrintFailed], setBound: [2, specSetBound], lazyEq: [2, specLazyEq], boundCache: [2, specBoundCache],
  unionLazy: [2, specUnionLazy], bagRange: [2, specBagRange], cachedLazy: [2, specCachedLazy], hugeFactor: [2, specHugeFactor],
  rangeToSet: [0, specRangeToSet] };
// (a family of weight 0 is drawn only where --families names it)
const DRAW = Object.entries(FAMILIES).filter(([n, [w]]) => opt('--families') ? opt('--families').split(',').includes(n) : w > 0).flatMap(([, [w, f]]) => Array(Math.max(w, 1)).fill(f));
function spec(r, name) {
  return DRAW[r.int(DRAW.length)](r, name);
}

// ---- running ----
const norm = (s, dir) => s.split(dir).join('DIR').replace(/\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/g, 'T').replace(/with \d+ workers? on \d+ cores/, 'with W')
  .replace(/Finished in \d+\w*( \d+\w+)?/, 'Finished in').replace(/\(([\d,]+) s\/min\)|\(([\d,]+) ds\/min\)/g, '(R)')
  .replace(/^The search continues with 1 worker instead of \d+: .*\n/m, '').replace(/clock = \d+/g, 'clock = T')
  .replace(/\(everystate \d+\.\d+\.\d+/g, '(everystate V'); // the version in the banner
const SIDE = ['side.log', 'side.csv'];
// (a specification with a <name>.limit file runs, on Linux, with that many KB of address space, as a replay
// case with one does: what 0.4.1 never builds must not be built)
function run(bin, dir, name, flags, env) {
  for (const f of SIDE) fs.rmSync(path.join(dir, f), { force: true });
  const argv = [...flags, '-config', `${name}.cfg`, `${name}.tla`];
  const limit = path.join(dir, `${name}.limit`);
  const [cmd, cmdArgs] = fs.existsSync(limit) && process.platform === 'linux'
    ? ['sh', ['-c', `ulimit -v ${Number(fs.readFileSync(limit, 'utf8'))} && exec "$0" "$@"`, bin, ...argv]] : [bin, argv];
  return new Promise(resolve => {
    const p = spawn(cmd, cmdArgs, { cwd: dir, env: { ...process.env, ...env } });
    let out = '', err = '';
    p.stdout.on('data', d => { out += d; });
    p.stderr.on('data', d => { err += d; });
    const t = setTimeout(() => p.kill('SIGKILL'), TIMEOUT);
    p.on('close', (code, sig) => {
      clearTimeout(t);
      const files = SIDE.filter(f => fs.existsSync(path.join(dir, f))).map(f => `${f}:\n${fs.readFileSync(path.join(dir, f), 'utf8')}`).join('');
      resolve({ out: norm(out + err, dir) + `exit ${code ?? sig}\n` + files, timedOut: sig === 'SIGKILL' });
    });
  });
}

if (args.includes('--print')) {
  const s = spec(rng(SEED), `F${SEED}`);
  process.stdout.write(s.tla + '---- cfg\n' + s.cfg + (s.flags.length ? `---- flags ${s.flags.join(' ')}\n` : ''));
  process.exit(0);
}
if (!BASE) throw new Error('--base <everystate 0.4.1> is required');
const keep = opt('--keep', '');
const root = keep || fs.mkdtempSync(path.join(os.tmpdir(), 'replay-fuzz-'));
fs.mkdirSync(root, { recursive: true });
const tally = { answers: 0, tlcPrior: 0, tlcPriorPrints: 0, tlcOnly: 0, same: 0, diff: 0, timeout: 0, unstable: 0, workers: 0, workersAs: 0, workersPrints: 0, workersOwn: 0, workersLevel: 0, workersStep: 0, effects: 0, tlc: 0, tlcView: 0, tlcError: 0, unionOrder: 0, printing: 0, precedence: 0, levelFilter: 0, once: 0, refuses: 0, prior: 0 }, outcomes = {}, diffs = [];
// Why an output cannot be a run's: a line twice or out of order, or a verdict after another.
export function incoherent(out) {
  const lines = out.split('\n'), why = [];
  const count = re => lines.filter(l => re.test(l)).length;
  if (count(/^Computing initial states\.\.\.$/) > 1) why.push('the initial states announced twice');
  if (count(/^Finished computing initial states/) > 1) why.push('the initial states finished twice');
  const fin = lines.findIndex(l => l.startsWith('Finished computing initial states'));
  if (fin >= 0 && lines.slice(fin).some(l => /violated by the initial state|^While working on the initial state/.test(l))) why.push('an initial state violated after the initial states finished');
  const pass = lines.some(l => l.startsWith('Model checking completed. No error has been found.'));
  if (pass && lines.some(l => /^Error: /.test(l))) why.push('a pass and an error');
  const t = lines.findIndex(l => /^Checking (\d+ branches of )?temporal properties for the complete state space/.test(l));
  if (t >= 0) {
    const p = lines[t - 1]?.match(/^Progress\(\d+\) at T: ([\d,]+) states generated, ([\d,]+) distinct states found, 0 states left on queue\.$/);
    const end = lines.slice(t).find(l => /^\d+ states generated, \d+ distinct states found, \d+ states left on queue\.$/.test(l))?.match(/^(\d+) states generated, (\d+) distinct/);
    if (p && end && (p[1].replaceAll(',', '') !== end[1] || p[2].replaceAll(',', '') !== end[2])) why.push('the counts after the temporal checking differ from those before it');
    if ((pass || lines.some(l => l.startsWith('Error: Temporal properties were violated'))) && !lines.slice(t).some(l => l.startsWith('Finished checking temporal properties'))) why.push('the temporal checking never finished');
  }
  return why;
}
// The output without the behaviour and what only the report of a behaviour evaluates (an ALIAS: what it
// printed, the commands it ran, the lines it wrote), and without the line that says it is not printed.
const NOT_PRINTED = /^everystate: the behavior is not printed: .*\n/gm;
const bare = out => out.replace(NOT_PRINTED, '')
  .replace(/^Error: The behavior up to this point is:\n[\s\S]*?(?=^(\d+ states generated|Finished in|The error occurred when|Error: ))/m, '')
  .replace(/^Error: The following behavior constitutes a counter-example:\n[\s\S]*?(?=^Finished checking temporal properties)/m, '')
  .replace(/^<<"alias", \d+>>\n/gm, '').replace(/^alias( \d+)?\n/gm, '').replace(/^(side\.log|side\.csv):\n(?=side\.|$)/gm, '');
const passes = out => out.includes('No error has been found');
// an output with every printed value taken out (a state's, a PrintT's, one in a message, and the lines of a
// value printed over several), up to the exit status; and what follows it, the files written
const skeleton = out => out.slice(0, out.search(/^exit /m)).split('\n').filter(l => !/^\s+\S/.test(l))
  .map(l => /^\d+ states generated/.test(l) ? l : l.replace(/^((?:\/\\ )?\w+ = ).*/, '$1<value>').replace(/^(<<|"|\{|\[|\(|-?\d|TRUE|FALSE).*/, '<value>')).join('\n');
const files = out => out.slice(out.search(/^exit /m));
const verdict = out => passes(out) ? 'no error' : (out.match(/^Error: (.*)$/m)?.[1] ?? 'other').replace(/\d+/g, 'N');
const counts = out => out.match(/^\d+ states generated, \d+ distinct states found, \d+ states left on queue\.$/m)?.[0];
// the kind of verdict, which TLC words otherwise for errors (and for an invariant false at the start)
const kind = out => passes(out) ? 'ok' : /^Error: (Invariant \w+ is violated|The invariant of \w+ is equal to FALSE)/m.test(out) ? 'invariant' : /^Error: Deadlock reached/m.test(out) ? 'deadlock' : /^Error: Action property/m.test(out) ? 'action' : 'error';
// the output without the words of its error: from the error's first line to the behaviour or the counts
const noErrorText = out => out.replace(/^Error: (?!The behavior)[\s\S]*?(?=^Error: The behavior|^\d+ states generated|^Finished in)/m, 'Error:\n');
// what the search prints (PrintT, progress), and the report of its result from the verdict on
const reportAt = out => { const k = out.search(/^(Error: |Model checking completed\.)/m); return k < 0 ? out.length : k; };
const searchPart = out => out.slice(0, reportAt(out));
const reportPart = out => out.slice(reportAt(out));
// TLC's output on the specification in `dir` (see --tlc)
// (TLC 1.7.4 has no ALIAS, whose key it reads as an invariant's name: it runs with a configuration without
// one, which gives the same verdict and counts, as an alias changes only how a behaviour is printed)
// what the specification printed before the verdict (TLC prints again while it rebuilds a behaviour)
const printed = out => { const lines = out.split('\n'), end = lines.findIndex(l => /^(Error: |Model checking completed)/.test(l));
  return lines.slice(0, end < 0 ? lines.length : end).filter(l => /^(<<|"|\{|\[|\(|-?\d|TRUE|FALSE)/.test(l) && !/^\d+ states generated|^\(Use the -nowarning/.test(l))
    .join('\n').replaceAll('<< >>', '<<>>'); }; // (TLC prints the empty function as << >>, everystate as the empty tuple)
function tlc(dir, name, flags, seconds) {
  const cfg = fs.readFileSync(path.join(dir, `${name}.cfg`), 'utf8');
  fs.writeFileSync(path.join(dir, `${name}.tlc.cfg`), cfg.replace(/^ALIAS .*\n/m, ''));
  return new Promise(resolve => {
    // (in a process group of its own, killed whole at the timeout: `sh -c` (dash) runs the command as its child, and a
    // java left running holds the output open, so the run would never end)
    const p = spawn('sh', ['-c', `${TLC} "$@"`, 'tlc', ...flags, '-config', `${name}.tlc.cfg`, `${name}.tla`], { cwd: dir, detached: true });
    let out = '';
    p.stdout.on('data', d => { out += d; });
    p.stderr.on('data', d => { out += d; });
    const t = setTimeout(() => { try { process.kill(-p.pid, 'SIGKILL'); } catch { p.kill('SIGKILL'); } }, seconds ? seconds * 1000 : 4 * TIMEOUT);
    p.on('close', () => { clearTimeout(t); resolve(out); });
  });
}
async function one(i) {
  const seed = SEED * 1000003 + i, name = `F${seed}`, s = spec(rng(seed), name);
  const dir = path.join(root, name);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, `${name}.tla`), s.tla);
  fs.writeFileSync(path.join(dir, `${name}.cfg`), s.cfg);
  if (s.limit) fs.writeFileSync(path.join(dir, `${name}.limit`), String(s.limit));
  const want = await run(BASE, dir, name, s.flags, {});
  // (a family held to TLC's verdict runs where 0.4.1 times out too: TLC decides it)
  if (want.timedOut && !(s.tlcVerdict && TLC)) { tally.timeout++; fs.rmSync(dir, { recursive: true, force: true }); return; }
  const v = verdict(want.out);
  outcomes[v] = (outcomes[v] ?? 0) + 1;
  let bad = [];
  const outs = [];
  for (const [label, flags, env] of MODES) {
    const got = await run(BIN, dir, name, [...s.flags, ...flags], env);
    outs.push([label, got.out]);
    if (got.out !== want.out) bad.push([label, got.out]);
  }
  // a filter that fails runs its effect once, wherever it is printed (an ALIAS's once for each state of the
  // behaviour, which builds it again): in every mode, whatever 0.4.1 does
  const tag = s.once && (l => l === `"${s.once.tag}"` || l === s.once.tag);
  if (s.once) {
    const times = out => out.split('\n').filter(tag).length;
    const most = out => s.once.perState ? Math.max(1, (out.match(/^State \d+:/gm) ?? []).length) : 1;
    const twice = outs.find(([, out]) => times(out) > most(out));
    if (twice) {
      tally.diff++;
      diffs.push(`DIFF ${dir} with ${twice[0]}: a failed filter's effect ran ${times(twice[1])} times`);
      fs.writeFileSync(path.join(dir, 'base.out'), want.out);
      for (const [label, out] of outs) fs.writeFileSync(path.join(dir, `${label.replaceAll(/[^a-z0-9]+/gi, '_')}.out`), out);
      console.log(diffs.at(-1));
      return;
    }
  }
  // the step cache must not change what a specification gives: off, and given to every unit, at one worker
  if (s.cacheOracle) {
    const one = outs.find(([label]) => label === '1 worker')?.[1];
    for (const mode of ['off', 'always']) {
      const got = (await run(BIN, dir, name, s.flags, { EVERYSTATE_STEP_CACHE: mode })).out;
      if (one !== undefined && got !== one) {
        tally.diff++;
        diffs.push(`DIFF ${dir} with EVERYSTATE_STEP_CACHE=${mode}: another output than with the step cache as it is`);
        fs.writeFileSync(path.join(dir, 'one.out'), one);
        fs.writeFileSync(path.join(dir, `cache-${mode}.out`), got);
        console.log(diffs.at(-1));
        return;
      }
    }
  }
  const done = (what, line) => {
    tally[what]++;
    console.log(`${line} ${dir}`);
    if (!keep) fs.rmSync(dir, { recursive: true, force: true });
  };
  let tlcRun;
  const tlcOnce = () => (tlcRun ??= tlc(dir, name, s.flags, s.tlcSeconds));
  // Where 0.4.1 has neither TLC's bound on a set nor TLC's equality of two sets of a kind (`tlcVerdict`), every mode
  // must have TLC's kind of verdict, TLC's counts (for an error, only its kind) and, with `printed`, what TLC printed.
  // A mode that differs is counted apart when the prior build (--prior) differs from TLC the same way there: a
  // difference this round neither made nor fixed.
  if (s.tlcVerdict && TLC) {
    const t = await tlcOnce();
    const asTlc = out => kind(out) === kind(t) && (kind(t) === 'error' || counts(out) === counts(t)) && (!s.printed || printed(out) === printed(t));
    const sameWay = (a, b) => kind(a) === kind(b) && (kind(a) === 'error' || counts(a) === counts(b)) && (!s.printed || printed(a) === printed(b));
    if (!/^(Error: |Model checking completed)/m.test(t)) {
      if (want.timedOut) return done('timeout', 'TIMED-OUT-UNDER-0.4.1-AND-TLC');
    } else {
      const off = outs.filter(([, out]) => !asTlc(out));
      // the one wrong verdict for the Minds runner, which sends every error to TLC: an answer where TLC fails, counted
      // whatever else explains it (a prior build that answers too)
      const answers = kind(t) === 'error' ? off.filter(([, out]) => kind(out) !== 'error' && !/^Error: (Parsing|Semantic)/m.test(out)) : [];
      if (answers.length) {
        tally.answers++;
        console.log(`ANSWERS-WHERE-TLC-FAILS ${dir} with ${answers.map(o => o[0]).join(', ')} (this: ${kind(answers[0][1])})`);
      }
      if (off.length) {
        fs.writeFileSync(path.join(dir, 'tlc.out'), t);
        for (const [label, out] of off) fs.writeFileSync(path.join(dir, `${label.replaceAll(/[^a-z0-9]+/gi, '_')}.out`), out);
        for (const P of PRIORS) {
          const prior = [];
          for (const [label] of off) { const m = MODES.find(x => x[0] === label); prior.push(await runPrior(P, dir, name, [...s.flags, ...m[1]], m[2])); }
          if (off.every(([, out], k) => sameWay(out, prior[k]))) {
            return done('tlcPrior', `AS-THE-PRIOR-BUILD-NOT-TLC (${path.basename(P)}; this: ${kind(off[0][1])}; TLC: ${kind(t)}; modes: ${off.map(o => o[0]).join(', ')})`);
          }
          // TLC's verdict and counts, printing what the prior build prints: this build evaluates what that one does
          // (each filter of a product whole, once), where TLC enumerates a filter otherwise (again for each element
          // of the factors before it, or not past its first element where the bound stops it first)
          if (off.every(([, out], k) => kind(out) === kind(t) && (kind(t) === 'error' || counts(out) === counts(t)) && printed(out) === printed(prior[k]))) {
            return done('tlcPriorPrints', `TLC'S-VERDICT-AS-THE-PRIOR-BUILD-PRINTS (${path.basename(P)}; ${kind(t)}; modes: ${off.map(o => o[0]).join(', ')})`);
          }
        }
        tally.diff++;
        diffs.push(`DIFF ${dir} with ${off.map(o => o[0]).join(', ')}: not TLC's ${['kind', 'counts', 'printed'].filter(k => k !== 'printed' || s.printed).join(', ')} (this: ${kind(off[0][1])}; TLC: ${kind(t)})`);
        console.log(diffs.at(-1));
        return;
      }
      if (want.timedOut) return done('tlcOnly', `AS-TLC-WHERE-0.4.1-TIMED-OUT (${kind(t)})`);
    }
  }
  // One worker and TLC fingerprint a successor at the level of the state expanded, and so do this build's
  // workers, where 0.4.1's took the successor's own level (`specPrefetch`'s successor that equals an
  // initial state at one level only): a worker mode must find the verdict one worker finds (unless a
  // definition reads the level, whose race is counted below)
  const levelDefinition = /^\w+(\[[^\]]*\])? == .*\{\w+ \\in .*TLCGet\("level"\)/m.test(s.tla);
  if (s.workersVerdict && !levelDefinition) {
    const one = outs.find(([label]) => label === '1 worker')?.[1];
    const wrong = one === undefined ? [] : outs.filter(([label, out]) => label.startsWith('3 workers') && passes(out) !== passes(one));
    if (wrong.length) {
      tally.diff++;
      diffs.push(`DIFF ${dir} with ${wrong.map(w => w[0]).join(', ')}: another verdict than one worker`);
      fs.writeFileSync(path.join(dir, 'base.out'), want.out);
      for (const [label, out] of outs) fs.writeFileSync(path.join(dir, `${label.replaceAll(/[^a-z0-9]+/gi, '_')}.out`), out);
      console.log(diffs.at(-1));
      return;
    }
  }
  // an output a run cannot have is a difference whatever else holds
  const broken = bad.find(([, out]) => incoherent(out).length);
  if (broken) {
    tally.diff++;
    diffs.push(`DIFF ${dir} with ${broken[0]}: ${incoherent(broken[1]).join(', ')}`);
    fs.writeFileSync(path.join(dir, 'base.out'), want.out);
    for (const [label, out] of bad) fs.writeFileSync(path.join(dir, `${label.replaceAll(/[^a-z0-9]+/gi, '_')}.out`), out);
    console.log(diffs.at(-1));
    return;
  }
  if (bad.length) {
    const again = await run(BASE, dir, name, s.flags, {});
    if (again.out !== want.out) { tally.unstable++; return; }
    // with no archive, the search ran a command, wrote a file or printed a line, so a behaviour of dropped states is not
    // printed: 0.4.1's verdict, counts and files, each effect once, with a line on standard error
    const unrepeatable = /the behavior is not printed: the search ran a command, wrote a file, printed a line or read the clock/;
    if (bad.every(([label, out]) => label.endsWith('no archive') && unrepeatable.test(out) && bare(out) === bare(want.out))) return done('effects', 'EFFECTS-ONCE-NO-BEHAVIOUR');
    // With workers, the whole output as 0.4.1 with 3 workers prints it (each thread has its own caches, and
    // so do 0.4.1's). With no archive and every state dropped, a violation's report is one worker's, or,
    // where the new search with one worker finds another result, the search's own verdict and counts
    // without the behaviour, with a line on standard error. Up to six tries of 0.4.1 with 3 workers.
    if (bad.every(([label]) => label.startsWith('3 workers'))) {
      const seen = [];
      const own = /the behavior is not printed: a new search with one worker does not find the same violation/;
      const oneWorker = out => own.test(out) ? [want.out, ...seen].some(w => !passes(w) && bare(w) === bare(out))
        : (passes(out) && seen.includes(out)) || (!passes(out) && reportPart(out) === reportPart(want.out) && [want.out, ...seen].some(w => searchPart(w) === searchPart(out)));
      const as = (label, out) => seen.includes(out) || (label.endsWith('no archive') && oneWorker(out));
      for (let k = 0; k < 6 && !bad.every(([label, out]) => as(label, out)); k++) seen.push((await run(BASE, dir, name, [...s.flags, '-workers', '3'], par)).out);
      if (bad.every(([label, out]) => as(label, out))) {
        fs.writeFileSync(path.join(dir, 'base-3-workers.out'), seen.join('----\n'));
        if (bad.some(([, out]) => own.test(out))) {
          const t = TLC ? kind(await tlc(dir, name, s.flags)) : 'not run';
          return done('workersOwn', `THE-SEARCH-VERDICT-WITHOUT-BEHAVIOUR (with one worker: ${v}; with workers: ${verdict(bad.find(([, out]) => own.test(out))[1])}; TLC: ${t})`);
        }
        if (bad.some(([, out]) => !passes(out) && !seen.includes(out))) return done('workersPrints', 'AS-ONE-WORKER-AFTER-THE-SEARCH-PRINTS');
        if (bad.some(([, out]) => !passes(out))) return done('workersAs', 'VIOLATION-AS-0.4.1-WITH-WORKERS');
        return done('workers', 'AS-0.4.1-WITH-WORKERS');
      }
      // a definition holding a set filter that reads the level: each thread caches it when it first
      // evaluates it and enumerates the filter at its own level, which 0.4.1's workers race on too
      if (levelDefinition) return done('workersLevel', 'WORKERS-LEVEL-DEFINITION');
      // z' = y across a lazy set and its elements (specStepCache's y): each thread's step cache decides how
      // z is written (which a trace, ToString or PrintT shows), and so which state a step reaches and the
      // verdict, and 0.4.1's workers race on it too, so which result a run gets is the race's. What is
      // printed follows the rule: the workers' own result from the states they found, or, where a state of
      // the behaviour was dropped with no archive, a pass, one worker's report, or the search's verdict
      // without the behaviour; either way a coherent output (checked above).
      if (/z' = y/.test(s.tla) && /y = IF x = \d+ THEN .+ ELSE IF x = \d+ THEN .+ ELSE \{x \+ 10\}/.test(s.tla)) return done('workersStep', 'WORKERS-STEP-CACHE');
    }
    // 0.4.1's kind of verdict and output but for printed values (in a message too) and the lines a failed
    // filter's effect wrote, which 0.4.1 ran again where it printed the sets around the filter (`printFailed`)
    if (s.once && bad.length === MODES.length && bad.every(([, out]) => out === bad[0][1])) {
      const strip = out => out.split('\n').filter(l => !tag(l)).join('\n');
      const got = strip(bad[0][1]), base = strip(want.out);
      if (kind(got) === kind(base) && skeleton(noErrorText(got)) === skeleton(noErrorText(base)) && files(got) === files(base)) return done('once', 'EACH-EFFECT-ONCE-AS-0.4.1-BUT-FOR-PRINTED-VALUES');
    }
    let tlcOut;
    // (TLC 1.7.4 has neither IOUtils nor CSV: it fails such a specification whatever this build does, but for
    // one that runs commands only for the lines they leave (`printFailed`), of which TLC reads a copy with each
    // command's exit value 0)
    const plain = s.once && /^EXTENDS .*\bIOUtils\b/m.test(s.tla) && path.join(dir, 'plain');
    if (plain) {
      fs.mkdirSync(plain, { recursive: true });
      fs.writeFileSync(path.join(plain, `${name}.tla`), s.tla.replace(/IOExec\(<<.*?>>\)\.exitValue/g, '0').replace(/^(EXTENDS .*), IOUtils$/m, '$1'));
      fs.writeFileSync(path.join(plain, `${name}.cfg`), s.cfg);
    }
    if (TLC && bad.length === MODES.length && bad.every(([, out]) => out === bad[0][1]) && (plain || !/^EXTENDS .*\b(IOUtils|CSV)\b/m.test(s.tla))) {
      // the same in every mode, and not 0.4.1's: TLC's kind of verdict, with TLC's counts where 0.4.1's
      // kind differs, or else 0.4.1's output but for the words of an error?
      const got = bad[0][1], t = tlcOut = plain ? await tlc(plain, name, s.flags) : await tlcOnce();
      if (kind(t) === kind(got) && (counts(t) === counts(got) || (kind(got) === kind(want.out) && noErrorText(got) === noErrorText(want.out))) && (!s.printed || printed(t) === printed(got))) {
        fs.writeFileSync(path.join(dir, 'base.out'), want.out);
        fs.writeFileSync(path.join(dir, 'new.out'), got);
        fs.writeFileSync(path.join(dir, 'tlc.out'), t);
        return done('tlc', `AS-TLC (${kind(t)}; 0.4.1: ${kind(want.out)})`);
      }
      // an error where TLC's, at another step: TLC computes every variable of a state it finds and
      // everystate, as 0.4.1, only what a VIEW reads; everystate computes `S \ T` of an explicit S at
      // once where TLC computes it when it fingerprints the state; and it counts an initial state that
      // fails among those generated
      const attempt = out => out.match(/Attempted[^\n]*/)?.[0];
      if (kind(t) === 'error' && kind(got) === 'error' && (/^VIEW /m.test(s.cfg) || (attempt(t) && attempt(t) === attempt(got)))) {
        fs.writeFileSync(path.join(dir, 'tlc.out'), t);
        return done('tlcView', `AS-TLC-LATER (0.4.1: ${kind(want.out)})`);
      }
      // an error where TLC fails too, at another step or comparing other values first (each compares
      // the elements of a set in its own order)
      if (kind(t) === 'error' && kind(got) === 'error') {
        fs.writeFileSync(path.join(dir, 'tlc.out'), t);
        return done('tlcError', `AN-ERROR-WHERE-TLC-FAILS (0.4.1: ${kind(want.out)})`);
      }
      // a refusal: an error where TLC answers, which the runner meets by falling back to TLC (the rule every
      // grid holds this build to: it may refuse what TLC evaluates, never answer where TLC fails)
      if (kind(t) !== 'error' && kind(got) === 'error') {
        fs.writeFileSync(path.join(dir, 'tlc.out'), t);
        return done('refuses', `REFUSES-WHERE-TLC-ANSWERS (TLC: ${kind(t)}; 0.4.1: ${kind(want.out)})`);
      }
    }
    // 0.4.1's verdict, counts, files and exit status, and every line but those that print a value (a state of
    // the behaviour, a PrintT, a value in a message) in the same place: a lazy set printed as TLC prints it
    // (`printEmpty` and `printError` hold such prints to TLC's own), where 0.4.1 wrote it as it is written
    const same = bad.length === MODES.length && bad.every(([, out]) => out === bad[0][1]);
    if (same && skeleton(bad[0][1]) === skeleton(want.out) && files(bad[0][1]) === files(want.out)) return done('printing', 'AS-0.4.1-BUT-FOR-PRINTED-VALUES');
    // a set filter that reads the level, which everystate evaluates at the level where it is enumerated and TLC
    // at the level of the state that made it (an action property, a VIEW, a definition), in 0.4.1 too: TLC's
    // kind of verdict, or 0.4.1's verdict and counts
    const levelFilter = /\\in [^\n:]*:[^\n]*TLCGet\("level"\)/.test(s.tla);
    if (same && levelFilter && ((tlcOut !== undefined && kind(tlcOut) === kind(bad[0][1])) || (kind(want.out) === kind(bad[0][1]) && counts(want.out) === counts(bad[0][1])))) {
      return done('levelFilter', `A-LEVEL-READING-FILTER (this: ${kind(bad[0][1])}; TLC: ${tlcOut === undefined ? 'not run' : kind(tlcOut)}; 0.4.1: ${kind(want.out)})`);
    }
    // a specification TLC 1.7.4 cannot run (IOUtils, CSV) that SANY 1.7.4 rejects for a precedence conflict,
    // as this build does where 0.4.1 parsed it: TLC reads a copy with each command and file write a constant
    if (same && TLC && /^Error: Parsing or semantic analysis failed/m.test(bad[0][1]) && /Precedence conflict between ops/.test(bad[0][1]) && !/Parsing or semantic analysis failed/.test(want.out)) {
      const plain = s.tla.replace(/IOExec\(<<[^>]*>>\)\.exitValue/g, '0').replace(/CSVWrite\([^)]*\)/g, 'TRUE').replace(/^EXTENDS (.*?)(, IOUtils)?(, CSV)?$/m, 'EXTENDS $1');
      const sub = path.join(dir, 'sany');
      fs.mkdirSync(sub, { recursive: true });
      fs.writeFileSync(path.join(sub, `${name}.tla`), plain);
      fs.writeFileSync(path.join(sub, `${name}.cfg`), s.cfg);
      if (/Precedence conflict/.test(await tlc(sub, name, s.flags))) return done('precedence', 'A-PRECEDENCE-CONFLICT-AS-SANY');
    }
    // an error where 0.4.1 fails at the same step, but for a union with one explicit side, built as TLC
    // builds it: that side first, so it prints first (as TLC prints it) and its elements are compared first
    const cupOrder = out => out.replace(/^((?:\/\\ )?\w+ = )(.+) \\cup (.+)$/mg, (m, p, a, b) => p + [a, b].sort().join(' \\cup '));
    if (bad.length === MODES.length && bad.every(([, out]) => out === bad[0][1]) && kind(bad[0][1]) === 'error' && kind(want.out) === 'error' && noErrorText(cupOrder(bad[0][1])) === noErrorText(cupOrder(want.out)) && /\\cup/.test(bad[0][1])) {
      return done('unionOrder', 'AS-0.4.1-BUT-FOR-THE-ORDER-OF-A-UNION');
    }
    // what the build before this round's fixes (--prior) prints too, in every mode that differs: a difference
    // this round neither made nor fixed, counted apart for a person to sort by cause
    for (const P of PRIORS) {
      const prior = [];
      for (const [label, flags, env] of MODES) prior.push([label, await runPrior(P, dir, name, [...s.flags, ...flags], env)]);
      if (bad.every(([label, out]) => prior.find(p => p[0] === label)?.[1] === out)) {
        fs.writeFileSync(path.join(dir, 'base.out'), want.out);
        if (tlcOut !== undefined) fs.writeFileSync(path.join(dir, 'tlc.out'), tlcOut);
        for (const [label, out] of bad) fs.writeFileSync(path.join(dir, `${label.replaceAll(/[^a-z0-9]+/gi, '_')}.out`), out);
        return done('prior', `AS-THE-PRIOR-BUILD (${path.basename(P)}; this: ${kind(bad[0][1])}; TLC: ${tlcOut === undefined ? 'not run' : kind(tlcOut)}; 0.4.1: ${kind(want.out)})`);
      }
    }
    tally.diff++;
    diffs.push(`DIFF ${dir} with ${bad.map(b => b[0]).join(', ')}`);
    fs.writeFileSync(path.join(dir, 'base.out'), want.out);
    if (tlcOut !== undefined) fs.writeFileSync(path.join(dir, 'tlc.out'), tlcOut);
    for (const [label, out] of bad) fs.writeFileSync(path.join(dir, `${label.replaceAll(/[^a-z0-9]+/gi, '_')}.out`), out);
    console.log(diffs.at(-1));
    return;
  }
  tally.same++;
  if (!keep) fs.rmSync(dir, { recursive: true, force: true });
}
let next = 0;
await Promise.all(Array.from({ length: JOBS }, async () => { while (next < N) await one(FROM + next++); }));
console.log(`replay-fuzz: ${N} specifications from seed ${SEED}${FROM ? ` and index ${FROM}` : ''} (bin ${BIN}, base ${BASE}): ${tally.same} identical in all ${MODES.length} modes, ${tally.diff} different, ${tally.timeout} timed out under 0.4.1, ${tally.unstable} not the same twice under 0.4.1, ${tally.effects} where, with no archive, the search ran a command, wrote a file or printed a line and a behaviour of dropped states is not printed (0.4.1's verdict, counts and files, each effect once), ${tally.workers} passing and different only with workers and there as 0.4.1 with 3 workers, ${tally.workersAs} violating and different only with workers and there as 0.4.1 with 3 workers, ${tally.workersPrints} violating and different only with workers in what the search printed, as 0.4.1 with 3 workers, before one worker's report, ${tally.workersOwn} different only with workers where one worker finds another result, so the search's verdict and counts are printed without the behaviour, as 0.4.1 with 3 workers finds them, ${tally.workersLevel} different only with workers where a definition holds a set filter that reads the level, ${tally.workersStep} different only with workers where each thread's step cache decides what the search finds (z' = y across a lazy set and its elements), printed by the rule, ${tally.tlc} the same in every mode with TLC's verdict and counts where 0.4.1 differs, ${tally.tlcView} the same in every mode with an error where TLC fails, at another step (a VIEW, an explicit set's difference, a failing initial state), ${tally.tlcError} the same in every mode with an error where TLC fails, comparing other values first, ${tally.unionOrder} the same in every mode with 0.4.1's error at the same step but for the order of a union with one explicit side, as TLC builds it, ${tally.printing} the same in every mode as 0.4.1 but for printed values (a lazy set printed as TLC prints it), ${tally.precedence} the same in every mode with the precedence conflict SANY 1.7.4 reports (a specification TLC cannot run, read with its commands and file writes as constants), ${tally.levelFilter} the same in every mode with a set filter that reads the level, with TLC's kind of verdict or 0.4.1's verdict and counts, ${tally.once} the same in every mode as 0.4.1 but for printed values, each effect of a failed filter once, ${tally.refuses} the same in every mode with an error where TLC answers (a refusal: the runner falls back to TLC), ${tally.prior} not explained by these rules and the prior build's own output (--prior ${PRIOR || 'not given'}), ${tally.tlcOnly} held to TLC's verdict where 0.4.1 timed out and with it in every mode, ${tally.tlcPrior} held to TLC's verdict and differing from it as a prior build does, ${tally.tlcPriorPrints} held to TLC's verdict, with its verdict and counts and what a prior build prints; ${tally.answers} held to TLC's verdict that answer in some mode where TLC fails (whatever else explains them)`);
console.log(`0.4.1 outcomes: ${JSON.stringify(outcomes)}`);
if (!keep && !tally.diff) fs.rmSync(root, { recursive: true, force: true });
process.exit(tally.diff ? 1 : 0);
