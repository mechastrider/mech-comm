import json
import os
from pathlib import Path
import shutil
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
ASSETS = Path(__file__).resolve().parent
OUT = Path(os.environ.get('BENCH_WORK_DIR', '/tmp/mech-command-benchmark'))
VERSIONS = {'main': '21a5703f45ec3c7ab2cb8a85393dcb27e9439ea3', 'beta': 'a5ee3862b48ab606b1074c6e630e78d999f20d04', 'merged': '0fd945f9b24483a6cc0316d4eee53c344f4d667c'}
ENV = os.environ | {
    'BENCH_PROFILES': str(OUT / 'merged/profiles'),
    'BENCH_CORPUS': str(OUT / 'corpus.json'),
}
SWITCH = '''
handle.set(Language::En);
let next = merge_nodes_with_system(repo.load_profile_nodes(&profile).unwrap(), Language::En);
let started = Instant::now();
let prepared = gate.prepare_profile(&next).unwrap();
row["prepare_ms"] = serde_json::json!(started.elapsed().as_secs_f64()*1000.0);
row["coexisting_memory"] = memory();
std::hint::black_box(&prepared);
drop(prepared);
'''

def build():
    for name, revision in VERSIONS.items():
        tree = OUT / name
        tree.mkdir(exist_ok=True)
        archive = subprocess.check_output(['git', 'archive', revision], cwd=ROOT)
        subprocess.run(['tar', '-xf', '-', '-C', str(tree)], input=archive, check=True)
        analyze = ('(a.analyze_compound(words), a.analyze(words))' if name == 'beta'
                   else 'let result = a.analyze_all(words); (result.compound, result.flat)')
        source = (OUT / 'probe.rs.in').read_text().replace('__ANALYZE__', analyze)
        source = source.replace('__SWITCH__', SWITCH if name != 'main' else 'panic!("unsupported");')
        (tree / 'tests/remeasure_probe.rs').write_text(source)
        print('BUILD', name, revision, flush=True)
        subprocess.run(['cargo', 'clean', '--release', '--target-dir', str(ROOT / 'target'), '-p', 'mech-comm-domain', '-p', 'mech-comm-application', '-p', 'mech-comm-infrastructure', '-p', 'mech-comm-integration-tests'], cwd=tree, env=ENV, check=True)
        with (OUT / f'build-{name}.jsonl').open('w') as stdout, (OUT / f'build-{name}.log').open('w') as stderr:
            subprocess.run(['cargo', 'test', '--release', '--test', 'remeasure_probe', '--no-run',
                            '--offline', '--message-format=json', '--target-dir', str(ROOT / 'target')],
                           cwd=tree, env=ENV, stdout=stdout, stderr=stderr, check=True)
        artifacts = [json.loads(line) for line in (OUT / f'build-{name}.jsonl').read_text().splitlines() if line.startswith('{')]
        executable = next(a['executable'] for a in artifacts if a.get('executable') and a.get('target', {}).get('name') == 'remeasure_probe')
        shutil.copy2(executable, OUT / f'probe-{name}')

def probe(name, mode, rep, profile='', language=''):
    label = f'{mode}-{name}-{profile}-{language}-{rep}'
    dest = OUT / f'{label}.json'
    env = ENV | {'BENCH_MODE': mode, 'BENCH_OUTPUT': str(dest), 'BENCH_PROFILE': profile, 'BENCH_LANGUAGE': language}
    started = time.monotonic()
    with (OUT / f'{label}.log').open('w') as log:
        subprocess.run([str(OUT / f'probe-{name}'), '--ignored', '--nocapture', '--test-threads=1'],
                       cwd=ROOT, env=env, stdout=log, stderr=log, check=True)
    rows = json.loads(dest.read_text())
    print('DONE', label, round(time.monotonic()-started, 2), 's', flush=True)
    return {'version': name, 'revision': VERSIONS[name], 'mode': mode, 'repeat': rep, 'rows': rows}

def main():
    OUT.mkdir(parents=True, exist_ok=False)
    shutil.copy2(ASSETS / 'analyzer_remeasure_corpus.json', OUT / 'corpus.json')
    shutil.copy2(ASSETS / 'analyzer_remeasure.rs.in', OUT / 'probe.rs.in')
    build()
    results = []
    for rep in range(3):
        names = list(VERSIONS)
        names = names[rep:] + names[:rep]
        for name in names:
            results.append(probe(name, 'replay', rep))
            (OUT / 'results.json').write_text(json.dumps(results, ensure_ascii=False))
    profiles = [('mw5clans.default', 'ru'), ('mw5clans.default', 'en'), ('mw5clans_wot.default', 'ru'), ('mw5clans_gb.default', 'ru')]
    for rep in range(3):
        for profile, language in profiles:
            for name in (['beta', 'merged'] if rep % 2 == 0 else ['merged', 'beta']):
                results.append(probe(name, 'profile', rep, profile, language))
                (OUT / 'results.json').write_text(json.dumps(results, ensure_ascii=False))
        for name in (['beta', 'merged'] if rep % 2 == 0 else ['merged', 'beta']):
            results.append(probe(name, 'switch', rep, 'mw5clans.default', 'ru'))
            (OUT / 'results.json').write_text(json.dumps(results, ensure_ascii=False))
    print('ALL DONE', len(results), flush=True)

if __name__ == '__main__':
    main()
