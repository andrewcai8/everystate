// A replay case against TLC 1.7.4: where this build prints otherwise than 0.4.1 by design, the case's
// expected output (<Case>.new.out) must be what TLC prints, in what both can print: the kind of verdict, the
// counts, every state of the behaviour (its action and the value of each variable) and what the
// specification printed (PrintT, Print), in order. Banners, warnings, times, the words of an error and where
// an action is in the module are not compared. A case TLC cannot run (one that changes its files mid-run, runs a command, or takes flags
// only everystate has) is listed as such.
//
// usage: node test/replay-tlc.mjs --tlc <command taking TLC's arguments> [--bin path/to/everystate]
//          [--case Name]... [--write]
//   --write writes <Case>.new.out from this build's run with one worker where it matches TLC and is the
//   same with 3 workers, and the case's expected output differs.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
const args = process.argv.slice(2);
const opt = (n, d) => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : d; };
const here = import.meta.dirname;
const bin = path.resolve(opt('--bin', path.resolve(here, '../target/release/everystate')));
const TLC = opt('--tlc');
if (!TLC) throw new Error('--tlc <command> is required');
const cases = path.join(here, 'replay');
const only = args.flatMap((a, i) => (a === '--case' ? [args[i + 1]] : []));
const write = args.includes('--write');
const own = (name, ext) => { const f = path.join(cases, `${name}.${ext}`); return fs.existsSync(f) ? fs.readFileSync(f, 'utf8') : undefined; };

function run(cmd, argv, cwd, env = {}, seconds = 120) {
  return new Promise(resolve => {
    // (in a process group of its own, killed whole at the timeout: `sh -c` (dash) runs TLC's command as its child, and
    // a java left running holds the output open, so the run would never end)
    const p = spawn(cmd, argv, { cwd, env: { ...process.env, ...env }, detached: true });
    let out = '';
    p.stdout.on('data', d => { out += d; });
    p.stderr.on('data', d => { out += d; });
    const t = setTimeout(() => { try { process.kill(-p.pid, 'SIGKILL'); } catch { p.kill('SIGKILL'); } }, seconds * 1000);
    p.on('close', (code, sig) => { clearTimeout(t); resolve({ out, code: code ?? sig }); });
  });
}
// What both print, from an output: the verdict's kind, the counts, the behaviour, the printed lines.
function parts(out) {
  const lines = out.split('\n');
  const kind = /No error has been found/.test(out) ? 'ok'
    : (out.match(/^Error: (Invariant \w+ is violated|Deadlock reached|Action property \w+ is violated|Temporal properties were violated)/m)?.[1]
      ?? (/^Error: /m.test(out) ? 'error' : 'none'));
  const counts = out.match(/^\d+ states generated, \d+ distinct states found, \d+ states left on queue\.$/m)?.[0] ?? '';
  const start = lines.findIndex(l => /^Error: The (behavior up to this point is|following behavior constitutes a counter-example):/.test(l));
  const trace = [];
  if (start >= 0) {
    for (const l of lines.slice(start + 1)) {
      if (/^\d+ states generated|^Error: |^Finished|^The depth/.test(l)) break;
      // a value continued on the next line (TLC's pretty-printer) is joined to its line; what TLC prints
      // while it rebuilds the behaviour (it runs the steps again, and their PrintT with them) is not the
      // behaviour, which everystate prints from the states the search found, each effect once
      if (/^\s+\S/.test(l) && trace.length && !/^State \d+:/.test(l.trim())) trace[trace.length - 1] += ' ' + l.trim();
      else if (!/^(State \d+:|\/\\ |\w+ = )/.test(l)) continue;
      // (an action's position is not compared: everystate's columns are its own)
      else if (l.trim()) trace.push(l.trim().replace(/^(State \d+: <\w+) line \d+, col \d+ to line \d+, col \d+ of module \w+>/, '$1>'));
    }
  }
  // what the specification printed up to the verdict (TLC prints again while it rebuilds a behaviour)
  const end = lines.findIndex(l => /^(Error: |Model checking completed)/.test(l));
  const printed = lines.slice(0, end < 0 ? lines.length : end).filter(l => /^(<<|"|\{|\[|\(|-?\d|TRUE|FALSE)/.test(l) && !/^\d+ states generated|^\(Use the -nowarning/.test(l));
  return { kind, counts, trace: trace.join('\n'), printed: printed.join('\n') };
}
const norm = (s, dir) => s.split(dir).join('DIR').replace(/\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/g, 'T').replace(/with \d+ workers? on \d+ cores/, 'with W')
  .replace(/Finished in \d+\w*( \d+\w+)?/, 'Finished in').replace(/\(([\d,]+) s\/min\)|\(([\d,]+) ds\/min\)/g, '(R)')
  .replace(/^The search continues with 1 worker instead of \d+: .*\n/m, '').replace(/clock = \d+/g, 'clock = T')
  .replace(/\(everystate \d+\.\d+\.\d+/g, '(everystate 0.4.1');
const par = { EVERYSTATE_PAR_MIN: '1', EVERYSTATE_PAR_CHUNK: '1' };
let bad = 0;
for (const name of fs.readdirSync(cases).filter(f => f.endsWith('.cfg')).map(f => f.slice(0, -4)).filter(n => !only.length || only.includes(n)).sort()) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'replay-tlc-'));
  for (const f of fs.readdirSync(cases)) if (/\.(tla|cfg)$/.test(f)) fs.copyFileSync(path.join(cases, f), path.join(dir, f));
  fs.writeFileSync(path.join(dir, 'data.json'), '[1]');
  const tla = own(name, 'tla');
  const why = own(name, 'mutate') ? 'changes its files mid-run' : own(name, 'flags') ? 'takes everystate flags' : /IOExec|IOEnv|CSVWrite|Serialize|JsonSerialize/.test(tla) ? 'runs a command or writes a file' : own(name, 'env') ? 'takes an environment' : '';
  const es = await run(bin, ['-config', `${name}.cfg`, `${name}.tla`], dir);
  const es3 = await run(bin, ['-workers', '3', '-config', `${name}.cfg`, `${name}.tla`], dir, par);
  const one = norm(es.out, dir) + `exit ${es.code}\n`;
  const three = norm(es3.out, dir) + `exit ${es3.code}\n`;
  const want = own(name, 'new.out') ?? own(name, 'out');
  let verdict;
  if (why) verdict = `TLC not run (${why})`;
  else {
    // TLC 1.7.4 has no ALIAS (it reads the key as an invariant's name): it runs without one, which prints
    // the same behaviour where the alias is the record of the variables
    const cfg = own(name, 'cfg');
    if (/^ALIAS /m.test(cfg)) fs.writeFileSync(path.join(dir, `${name}.cfg`), cfg.replace(/^ALIAS .*\n/m, ''));
    const t = await run('sh', ['-c', `${TLC} "$@"`, 'tlc', '-config', `${name}.cfg`, `${name}.tla`], dir);
    const [a, b] = [parts(t.out), parts(es.out)];
    const diff = ['kind', 'counts', 'trace', 'printed'].filter(k => a[k] !== b[k]);
    verdict = (diff.length ? `DIFFERS from TLC in ${diff.join(', ')}` : 'as TLC') + (/^ALIAS /m.test(cfg) ? ' (TLC run without ALIAS)' : '');
    if (diff.length) {
      bad++;
      for (const k of diff) console.log(`  ${name} ${k}:\n    TLC: ${a[k].replaceAll('\n', '\n         ')}\n    es:  ${b[k].replaceAll('\n', '\n         ')}`);
    }
  }
  const same3 = one === three;
  const moved = one !== want;
  console.log(`${name}: ${verdict}${same3 ? '' : '; 3 workers print otherwise'}${moved ? '; not the expected output' : ''}`);
  if (write && moved && same3 && verdict.startsWith('as TLC')) {
    fs.writeFileSync(path.join(cases, `${name}.new.out`), one);
    console.log(`  wrote ${name}.new.out`);
  }
  fs.rmSync(dir, { recursive: true, force: true });
}
if (bad) process.exit(1);
