// Traces of states that are no longer held, against everystate 0.4.1, which held every state: for each
// case in test/replay/ the whole output (verdict, counts, every trace state and action, exit status) must
// be the one 0.4.1 printed, in <Case>.out (one worker), apart from times, the worker count and the clock.
// Each case runs with one worker, with every state serialized and spilled (-frontier-mb 0), with 3 workers
// on every level, with 3 workers and every state spilled, and the last two again with no archive
// (EVERYSTATE_ARCHIVE_MB=0). A behaviour is printed from the states the search found, held or read back
// from the archive, so it is what 0.4.1 printed with as many workers: with one worker <Case>.out, with 3
// <Case>.3w.out where 0.4.1's workers print otherwise than its one worker. With no archive, a behaviour
// some of whose states were dropped is printed from a new search with one worker (`cli::exact_run`), so it
// is what 0.4.1 printed with one worker, or the verdict without the behaviour where that new search cannot
// run or finds another result.
//
// What a case leaves in side.log or side.csv (a command it ran, a line it wrote) is part of its output. A
// case with a <Case>.limit file runs, on Linux, with that many KB of address space: what 0.4.1 never
// builds must not be built. A case with a <Case>.timeout file is stopped after that many seconds: what
// 0.4.1 never walks through must not be walked through. A case with a <Case>.env file (JSON) runs with
// that environment. A case with a <Case>.mutate file (JSON: {"after": text, "write": {file: text},
// "remove": [file]}) has its files changed once its output holds that text, as an editor would change them
// while the search runs. A case with a <Case>.flags file runs with those flags too. Where this branch prints
// otherwise than 0.4.1 by design, which the module says, a case is compared with <Case>.<mode>.out in that
// mode (1w, mb0, 3w, 3w-mb0, mb0-noarch, 3w-mb0-noarch, and -notrace after one of the first four), else
// with <Case>.dropped.out in the modes with no archive (which drop every state), else with <Case>.new.out.
// An expected output may list the outputs any of which is right, one after the other with a line
// `----or----` between them: 0.4.1's workers can print another behaviour from one run to the next (each
// thread has its own step cache).
//
// The first four modes run again with -no-trace, whose output must be the one expected in that mode less
// the behaviour's lines (`noTrace`), with nothing on standard error; a case whose behaviour has effects of
// its own (an ALIAS that runs a command) has the output it expects in <Case>.notrace.out.
//
// The modes run are those of --modes (slugs, comma-separated; by default the modes this build has: 1w, 3w,
// 1w-notrace, 3w-notrace).
// The version in the banner is read as 0.4.1's.
//
// usage: node test/replay.mjs [--bin path/to/everystate] [--modes 1w,3w,1w-notrace,3w-notrace] [--update] [--case Name]...
//   --update writes the .out files from one plain run each: run it with the 0.4.1 binary.
//   --update --mode M --ext E writes <Case>.E from a run in mode M instead.
//   --case runs (or writes) only the cases named.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
const args = process.argv.slice(2);
const opt = (n, d) => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : d; };
const here = import.meta.dirname;
const bin = path.resolve(opt('--bin', process.env.EVERYSTATE_CMD ?? path.resolve(here, '../target/release/everystate')));
const update = args.includes('--update');
const cases = path.join(here, 'replay');
const only = args.flatMap((a, i) => (a === '--case' ? [args[i + 1]] : []));
const par = { EVERYSTATE_PAR_MIN: '1', EVERYSTATE_PAR_CHUNK: '1' };
const noArchive = { EVERYSTATE_ARCHIVE_MB: '0' };
// The modes this build has: -frontier-mb and the archive come with the steps that add them (`ALL` holds
// every mode, by its slug).
const ALL = [
  ['1 worker', '1w', [], {}],
  ['-frontier-mb 0', 'mb0', ['-frontier-mb', '0'], {}],
  ['3 workers', '3w', ['-workers', '3'], par],
  ['3 workers -frontier-mb 0', '3w-mb0', ['-workers', '3', '-frontier-mb', '0'], par],
  ['-frontier-mb 0 with no archive', 'mb0-noarch', ['-frontier-mb', '0'], noArchive],
  ['3 workers -frontier-mb 0 with no archive', '3w-mb0-noarch', ['-workers', '3', '-frontier-mb', '0'], { ...par, ...noArchive }],
  ['1 worker -no-trace', '1w-notrace', ['-no-trace'], {}],
  ['-frontier-mb 0 -no-trace', 'mb0-notrace', ['-no-trace', '-frontier-mb', '0'], {}],
  ['3 workers -no-trace', '3w-notrace', ['-no-trace', '-workers', '3'], par],
  ['3 workers -frontier-mb 0 -no-trace', '3w-mb0-notrace', ['-no-trace', '-workers', '3', '-frontier-mb', '0'], par],
];
const MODES = opt('--modes', '1w,3w,1w-notrace,3w-notrace').split(',');
const runs = MODES.map(m => ALL.find(r => r[1] === m) ?? (() => { throw new Error(`unknown mode ${m}`); })());
// -no-trace: an output less its behaviour, from `The behavior up to this point is:` or a temporal
// property's counter-example to the end of its last state, `trace` and `loopTo` in -json, and the line
// saying why a behaviour is not printed
// (a temporal counterexample found during the search ends at the counts: no stuttering line and no
// `Finished checking temporal properties`; one a deadlocked state completes follows the deadlock's behaviour)
const noTrace = s => s
  .replace(/^Error: The behavior up to this point is:\n[\s\S]*?(?=^\d+ states generated|^Error: The error occurred when TLC|^Error: Temporal properties were violated|^Finished in)/m, '')
  .replace(/^Error: The following behavior constitutes a counter-example:\n\n[\s\S]*?(?=^Finished checking temporal properties|^\d+ states generated)/m, '')
  .replace(/^everystate: the behavior is not printed: .*\n/m, '')
  .replace(/,"loopTo":-?\d+/, '').replace(/,"trace":\[.*\]\}$/m, '}');
// the case's own directory, so that a module it instantiates and the file it reads are found (copied
// again before each run, since a case may change its files)
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'replay-test-'));
const copy = () => { for (const f of fs.readdirSync(cases)) if (/\.(tla|cfg)$/.test(f)) fs.copyFileSync(path.join(cases, f), path.join(dir, f)); };
const norm = s => s.split(dir).join('DIR').replace(/\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/g, 'T').replace(/with \d+ workers? on \d+ cores/, 'with W')
  .replace(/Finished in \d+\w*( \d+\w+)?/, 'Finished in').replace(/\(([\d,]+) s\/min\)|\(([\d,]+) ds\/min\)/g, '(R)')
  .replace(/^The search continues with 1 worker instead of \d+: .*\n/m, '').replace(/clock = \d+/g, 'clock = T')
  .replace(/\(everystate \d+\.\d+\.\d+/g, '(everystate 0.4.1'); // the version in the banner: the expected outputs are 0.4.1's
const own = (name, ext) => { const f = path.join(cases, `${name}.${ext}`); return fs.existsSync(f) ? fs.readFileSync(f, 'utf8') : undefined; };
async function run(name, flags, env) {
  copy();
  fs.writeFileSync(path.join(dir, 'data.json'), '[1]');
  for (const f of ['side.log', 'side.csv', 'rw.json']) fs.rmSync(path.join(dir, f), { force: true });
  const limit = own(name, 'limit');
  const argv = [...(own(name, 'flags') ?? '').split(/\s+/).filter(Boolean), ...flags, '-config', `${name}.cfg`, `${name}.tla`];
  const [cmd, cmdArgs] = limit && process.platform === 'linux'
    ? ['sh', ['-c', `ulimit -v ${Number(limit)} && exec "$0" "$@"`, bin, ...argv]]
    : [bin, argv];
  const seconds = Number(own(name, 'timeout') ?? 120);
  const caseEnv = JSON.parse(own(name, 'env') ?? '{}');
  const mutate = JSON.parse(own(name, 'mutate') ?? 'null');
  const r = await new Promise(resolve => {
    const p = spawn(cmd, cmdArgs, { cwd: dir, env: { ...process.env, ...caseEnv, ...env } });
    let out = '', err = '', changed = false;
    p.stdout.on('data', d => {
      out += d;
      if (mutate && !changed && out.includes(mutate.after)) {
        changed = true;
        for (const [f, text] of Object.entries(mutate.write ?? {})) fs.writeFileSync(path.join(dir, f), text);
        for (const f of mutate.remove ?? []) fs.rmSync(path.join(dir, f), { force: true });
      }
    });
    p.stderr.on('data', d => { err += d; });
    const t = setTimeout(() => p.kill('SIGKILL'), seconds * 1000);
    p.on('close', (code, sig) => { clearTimeout(t); resolve({ out, err, code: code ?? sig }); });
  });
  const effects = ['side.log', 'side.csv'].filter(f => fs.existsSync(path.join(dir, f))).map(f => `${f}:\n${fs.readFileSync(path.join(dir, f), 'utf8')}`).join('');
  return norm(r.out + r.err) + `exit ${r.code}\n` + effects;
}
let failed = 0;
for (const name of fs.readdirSync(cases).filter(f => f.endsWith('.cfg')).map(f => f.slice(0, -4)).filter(n => !only.length || only.includes(n)).sort()) {
  if (update) {
    const [, slug, flags, env] = ALL.find(r => r[1] === opt('--mode', '1w'));
    const ext = opt('--ext', 'out');
    fs.writeFileSync(path.join(cases, `${name}.${ext}`), await run(name, flags, env));
    console.log(`wrote ${name}.${ext} (${slug})`);
    continue;
  }
  // where this branch prints otherwise than 0.4.1 by design, the case says why and <Case>.<mode>.out,
  // <Case>.dropped.out (the modes with no archive, which drop every state) or <Case>.new.out has it; with
  // workers, <Case>.3w.out has what 0.4.1 prints with 3 workers where that is not what it prints with one
  const plain = slug => own(name, `${slug}.out`) ?? ((slug.endsWith('-noarch') && own(name, 'dropped.out')) || (slug.startsWith('3w') && !slug.endsWith('-noarch') && own(name, '3w.out')) || own(name, 'new.out') || own(name, 'out'));
  const want = slug => !slug.endsWith('-notrace') ? plain(slug)
    : own(name, `${slug}.out`) ?? own(name, 'notrace.out') ?? plain(slug.slice(0, -'-notrace'.length)).split(/^----or----\n/m).map(noTrace).join('----or----\n');
  const bad = [];
  for (const [what, slug, flags, env] of runs) if (!want(slug).split(/^----or----\n/m).includes(await run(name, flags, env))) bad.push(what);
  if (bad.length) failed++;
  console.log(`${bad.length ? 'FAIL' : 'ok  '} ${name}${bad.length ? ': output differs from 0.4.1 with ' + bad.join(', ') : ''}`);
}
fs.rmSync(dir, { recursive: true, force: true });
if (failed) {
  console.log(`${failed} case(s) failed (bin: ${bin})`);
  process.exit(1);
}
