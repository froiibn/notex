"""Inventory GCC reference-harness diagnostics without hiding compiler output.

The baseline limits occurrences per source/kind. It is an audit budget, not a
compiler suppression: new groups and count increases fail verification.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
from upstream_inputs import upstream_dir


REASONS = {
    'macro-redefinition': 'Fixture macro definition; inspect guard/value rather than ignoring the diagnostic.',
    '-Wunused-variable': 'Shared fixture superset or ABI result consumed only by debug assertions.',
    '-Wunused-function': 'Shared fixture facade exposes methods used by only some lexer/controller cases.',
    '-Wunused-parameter': 'ABI-compatible fixture signatures retain parameters irrelevant to that case.',
    '-Wunused-but-set-parameter': 'Preserved native signature and test-local parameter state.',
    '-Wmissing-field-initializers': 'Omitted aggregate members are value/default initialized by C++; recorded explicitly.',
    '-Wmisleading-indentation': 'Remaining compact generated/extracted native statements; native differential suite remains required.',
    '-Wdeprecated-declarations': 'Legacy exported APIs are deliberately exercised for compatibility.',
    '-Wdeprecated-copy': 'Native copy/assignment contracts retained in the reference facade.',
    '-Wignored-qualifiers': 'Extracted native decltype/cast retains top-level cv qualifiers.',
    '-Wsign-compare': 'Native template signedness contract retained in generated/reference headers.',
    '-Wsubobject-linkage': 'Translation-unit-local fixture types appear in extracted native classes.',
    '-Wclass-memaccess': 'Reference representation-copy contract; inspect the location and differential ABI checks.',
    '-Wnonnull': 'Vendored TOML null keyword-list call is guarded by the non-identifier lexer state.',
    '-Wparentheses': 'Preserved generated/reference precedence; requires differential branch coverage.',
    '-Wrange-loop-construct': 'Reference loop retains its value/copy contract.',
    '-Wcast-function-type': 'Native function-pointer ABI conversion requires explicit review.',
}


def normalize(path, repository):
    value = path.replace('\\', '/')
    external = str(upstream_dir(repository)).replace('\\', '/') + '/'
    if value.lower().startswith(external.lower()):
        return value[len(external):]
    prefix = str(repository.resolve()).replace('\\', '/') + '/'
    if value.lower().startswith(prefix.lower()):
        value = value[len(prefix):]
    value = re.sub(r'rust-port/target/[^/]+/(?:debug|release)/build/notex-[^/]+/out/', 'generated/', value)
    return value


def category(path):
    if path.startswith(('scintilla/', 'lexilla/', 'boostregex/')):
        return 'read-only-vendor'
    if path.startswith('rust-port/tests/'):
        return 'test-fixture'
    if path.startswith('rust-port/engine/'):
        return 'native-adapter'
    if path.startswith('generated/'):
        return 'generated-or-extracted-native'
    return 'toolchain-or-other'


def inventory(log, repository):
    diagnostics = Counter()
    unparsed = []
    for line in log.splitlines():
        text = re.sub(r'^warning: notex@[^:]+:\s?', '', line)
        if ': warning:' not in text:
            continue
        match = re.match(r'(.+?):(\d+):(\d+): warning: (.*?) \[(-W[^\]]+)\]$', text)
        if not match:
            macro = re.match(r'(.+?):(\d+):(\d+): warning: (.+ redefined)$', text)
            if macro:
                source, row, column, message = macro.groups()
                diagnostics[(normalize(source, repository), int(row), int(column), message, 'macro-redefinition')] += 1
                continue
        if not match:
            unparsed.append(text)
            continue
        source, row, column, message, kind = match.groups()
        diagnostics[(normalize(source, repository), int(row), int(column), message, kind)] += 1
    details = []
    for (source, row, column, message, kind), count in sorted(diagnostics.items()):
        details.append(dict(source=source, line=row, column=column, message=message,
                            kind=kind, occurrences=count, category=category(source),
                            disposition=REASONS.get(kind, 'UNREVIEWED')))
    groups = Counter()
    for item in details:
        groups[(item['source'], item['kind'])] += item['occurrences']
    return details, groups, unparsed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--log', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--baseline', type=Path)
    parser.add_argument('--write-baseline', type=Path)
    parser.add_argument('--require-tests', action='store_true')
    parser.add_argument('--scope', default='x86_64-pc-windows-gnu/release/native-lexer-reference-tests')
    args = parser.parse_args()
    repository = Path(__file__).resolve().parents[2]
    raw = args.log.read_bytes()
    log = raw.decode('utf-8-sig', errors='replace')
    details, groups, unparsed = inventory(log, repository)
    unexpected = []
    for item in details:
        if item['kind'] not in REASONS:
            unexpected.append(item)
    tests_passed = 'test result: ok. 411 passed; 0 failed;' in log
    if args.baseline:
        baseline = json.loads(args.baseline.read_text(encoding='utf-8'))
        assert baseline.get('scope') == args.scope, 'Diagnostic budget belongs to a different configuration'
        budgets = {(x['source'], x['kind']): x['occurrences'] for x in baseline['groups']}
        for key, count in groups.items():
            if count > budgets.get(key, 0):
                unexpected.append(dict(source=key[0], kind=key[1], occurrences=count,
                                       budget=budgets.get(key, 0)))
    report = dict(schema=1, scope=args.scope, log=str(args.log), log_sha256=hashlib.sha256(raw).hexdigest(),
                  total_occurrences=sum(groups.values()), unique_diagnostics=len(details),
                  source_kind_groups=len(groups), native_tests_passed=tests_passed,
                  compiler_options_changed_by_tool=False, cpp_sources_modified_by_tool=False,
                  categories=dict(Counter({name: sum(x['occurrences'] for x in details if x['category'] == name)
                                           for name in sorted({x['category'] for x in details})})),
                  groups=[dict(source=p, kind=k, occurrences=n, disposition=REASONS.get(k, 'UNREVIEWED'))
                          for (p, k), n in sorted(groups.items())],
                  unparsed=unparsed, unexpected=unexpected, details=details)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding='utf-8')
    assert not unparsed, 'Unparsed compiler diagnostics require review'
    assert not unexpected, 'New or increased diagnostics require review'
    assert not args.require_tests or tests_passed, 'The native differential suite did not pass'
    if args.write_baseline:
        assert tests_passed, 'Write a budget only after the full native suite passes'
        baseline = {k: report[k] for k in ('schema', 'scope', 'total_occurrences', 'groups')}
        args.write_baseline.write_text(json.dumps(baseline, ensure_ascii=False, indent=2), encoding='utf-8')
    print(f"PASS diagnostic inventory: {report['total_occurrences']} occurrences, {len(groups)} source/kind groups")


if __name__ == '__main__':
    main()
