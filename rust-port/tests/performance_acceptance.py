"""Sequential Windows x64 benchmark for isolated portable editor copies."""

import argparse
import csv
import os
import platform
import xml.etree.ElementTree as ET
import ctypes as ct
from ctypes import wintypes as wt
from hashlib import sha256
import json
import math
from pathlib import Path
import shutil
import statistics
import struct
import subprocess
import time

# The checks read English texts, also on a Korean Windows.
os.environ.setdefault('NOTEX_UI_LANGUAGE', 'english')


USER = ct.WinDLL('user32', use_last_error=True)
KERNEL = ct.WinDLL('kernel32', use_last_error=True)
PSAPI = ct.WinDLL('psapi', use_last_error=True)
ENUM = ct.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


class Memory(ct.Structure):
    _fields_ = [('cb', wt.DWORD), ('faults', wt.DWORD)] + [(name, ct.c_size_t) for name in (
        'peak_working', 'working', 'peak_paged_pool', 'paged_pool',
        'peak_nonpaged_pool', 'nonpaged_pool', 'pagefile', 'peak_pagefile', 'private',
    )]


for lib, name, args, result in [
    (USER, 'EnumWindows', [ENUM, wt.LPARAM], wt.BOOL),
    (USER, 'EnumChildWindows', [wt.HWND, ENUM, wt.LPARAM], wt.BOOL),
    (USER, 'GetWindowThreadProcessId', [wt.HWND, ct.POINTER(wt.DWORD)], wt.DWORD),
    (USER, 'GetClassNameW', [wt.HWND, wt.LPWSTR, ct.c_int], ct.c_int),
    (USER, 'IsWindowVisible', [wt.HWND], wt.BOOL),
    (USER, 'SendMessageTimeoutW', [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM, wt.UINT,
                                 wt.UINT, ct.POINTER(ct.c_size_t)], ct.c_ssize_t),
    (USER, 'PostMessageW', [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM], wt.BOOL),
    (KERNEL, 'GetProcessTimes', [wt.HANDLE] + [ct.POINTER(wt.FILETIME)] * 4, wt.BOOL),
    (PSAPI, 'GetProcessMemoryInfo', [wt.HANDLE, ct.POINTER(Memory), wt.DWORD], wt.BOOL),
]:
    func = getattr(lib, name)
    func.argtypes, func.restype = args, result


MIB = 1024 * 1024
NPPMSG = 0x400 + 1000
NPPM_DOOPEN = NPPMSG + 77
NPPM_SAVECURRENTFILE = NPPMSG + 38
GET_LENGTH, GET_CHAR, GET_STYLE = 2006, 2007, 2010
GET_STYLE_BACKGROUND, GET_WRAP_MODE, GET_LEXER, COLOURISE = 2482, 2269, 4002, 4003


def command(hwnd, message, wparam=0, lparam=0, timeout=150):
    value = ct.c_size_t()
    if USER.SendMessageTimeoutW(hwnd, message, wparam, lparam, 0x22, timeout, ct.byref(value)):
        return value.value
    return None


def find_window(pid, wanted, parent=None):
    found = []
    buffer = ct.create_unicode_buffer(64)

    @ENUM
    def get(hwnd, _):
        candidate = wt.DWORD()
        USER.GetWindowThreadProcessId(hwnd, ct.byref(candidate))
        if candidate.value != pid or not USER.IsWindowVisible(hwnd):
            return True
        USER.GetClassNameW(hwnd, buffer, len(buffer))
        if buffer.value != wanted:
            return True
        found.append(hwnd)
        return False

    if parent is None:
        USER.EnumWindows(get, 0)
    else:
        USER.EnumChildWindows(parent, get, 0)
    return found[0] if found else None


def process_usage(handle):
    mem = Memory()
    mem.cb = ct.sizeof(mem)
    if not PSAPI.GetProcessMemoryInfo(handle, ct.byref(mem), mem.cb):
        raise ct.WinError(ct.get_last_error())
    clocks = [wt.FILETIME() for _ in range(4)]
    if not KERNEL.GetProcessTimes(handle, *(ct.byref(clock) for clock in clocks)):
        raise ct.WinError(ct.get_last_error())
    cpu_ms = sum((c.dwHighDateTime << 32) + c.dwLowDateTime for c in clocks[2:]) / 10_000
    return mem.private / MIB, mem.working / MIB, mem.peak_working / MIB, cpu_ms


def configure(app, profile, matched=False, reference_config=None):
    if app.startswith('notex'):
        (profile / 'editor-settings.json').write_text('{"appearance":"light","word_wrap":false}', encoding='utf-8')
        (profile / 'window-placement.json').write_text('{"bounds":[120,100,1560,1000],"maximized":false}', encoding='utf-8')
    else:
        (profile / 'config.xml').write_text('''<NotepadPlus><GUIConfigs>
  <GUIConfig name="AppPosition" x="120" y="100" width="1440" height="900" isMaximized="no"/>
  <GUIConfig name="DarkMode" enable="no"/>
  <GUIConfig name="noUpdate" autoUpdateMode="0">yes</GUIConfig>
  <GUIConfig name="ScintillaPrimaryView" Wrap="no"/>
</GUIConfigs></NotepadPlus>''', encoding='utf-8')

    if reference_config and not app.startswith('notex'):
        xml=ET.parse(reference_config)
        gui=xml.getroot().find('GUIConfigs')
        if gui is None:raise RuntimeError('Reference template lacks GUIConfigs')
        for name, attributes, body in [
            ('AppPosition',dict(x='120',y='100',width='1440',height='900',isMaximized='no'),None),
            ('DarkMode',dict(enable='no'),None),
            ('noUpdate',dict(autoUpdateMode='0'),'yes'),
            ('ScintillaPrimaryView',dict(Wrap='no'),None)]:
            node=next((x for x in gui if x.get('name')==name),None)
            if node is None:node=ET.SubElement(gui,'GUIConfig',name=name)
            node.attrib.update(attributes)
            if body:node.text=body
        xml.write(profile/'config.xml',encoding='utf-8',xml_declaration=True)
    if matched and not app.startswith('notex'):
        xml=ET.parse(profile/'config.xml')
        gui=xml.getroot().find('GUIConfigs')
        node=next((x for x in gui if x.get('name')=='MISC'),None)
        if node is None:node=ET.SubElement(gui,'GUIConfig',name='MISC')
        node.set('writeTechnologyEngine','0')
        theme=next((x for x in gui if x.get('name')=='stylerTheme'),None)
        if theme is None:theme=ET.SubElement(gui,'GUIConfig',name='stylerTheme')
        theme.set('path',str((profile/'stylers.xml').resolve()))
        xml.write(profile/'config.xml',encoding='utf-8',xml_declaration=True)


def prepare(root, upstream, notex, matched=False):
    destination = root / 'reference'
    destination.mkdir()
    for name in ('notepad++.exe', 'langs.model.xml', 'stylers.model.xml', 'contextMenu.xml', 'shortcuts.xml'):
        source = upstream / name
        if source.is_file():
            shutil.copyfile(source, destination / name)
    (destination / 'doLocalConf.xml').touch()
    (destination / 'disableNppAutoUpdate.xml').touch()
    if matched:
        xml=ET.parse(destination/'stylers.model.xml')
        style=next(x for x in xml.iter('WidgetStyle') if x.get('name')=='Default Style')
        style.set('fontName','Consolas');style.set('fontSize','11')
        xml.write(destination/'stylers.xml',encoding='utf-8',xml_declaration=True)
    profile = root / 'notex-profile'
    profile.mkdir()
    editors = {'original': (destination / 'notepad++.exe', destination, 'Notepad++'),
               'notex': (notex, profile, 'notex')}
    for exe, _, _ in editors.values():
        with exe.open('rb') as stream:
            stream.seek(0x3c)
            pe = struct.unpack('<I', stream.read(4))[0]
            stream.seek(pe)
            if stream.read(6) != b'PE\x00\x00\x64\x86':
                raise ValueError(f'Expected x64 PE: {exe}')
    return editors


def fixtures(root):
    files = {'empty': None}
    line = b'INFO sample subsystem=editor attempt=01 duration=0 status=ready '.ljust(127, b'x') + b'\n'
    for size in (10, 100):
        file = root / f'plain-{size}MiB.txt'
        with file.open('wb') as stream:
            for _ in range(size):
                stream.write(line * (MIB // len(line)))
            stream.seek(-len(b'__NOTEX_BENCH_NEEDLE__\n'), 2)
            stream.write(b'__NOTEX_BENCH_NEEDLE__\n')
        files[f'plain_{size}_MiB'] = file
    for language, suffix in [('cpp', 'cpp'), ('python', 'py'), ('html', 'html')]:
        file = root / f'syntax.{suffix}'
        with file.open('wb') as stream:
            for i in range(32768):
                text = (f'int sample_{i:05d}(int value) {{ return value * 42 + {i}; }} // sample\n' if language == 'cpp' else
                        f'def sample_{i:05d}(value):\n    # sample\n    return value + {i}\n' if language == 'python' else
                        f'<div class="sample">item {i}</div>\n')
                stream.write(text.encode('ascii'))
        files[language] = file
    return files


for name, args, result in [
    ('VirtualAllocEx', [wt.HANDLE, ct.c_void_p, ct.c_size_t, wt.DWORD, wt.DWORD], ct.c_void_p),
    ('VirtualFreeEx', [wt.HANDLE, ct.c_void_p, ct.c_size_t, wt.DWORD], wt.BOOL),
    ('WriteProcessMemory', [wt.HANDLE, ct.c_void_p, ct.c_void_p, ct.c_size_t, ct.c_void_p], wt.BOOL),
    ('GetSystemTimes', [ct.POINTER(wt.FILETIME)] * 3, wt.BOOL),
]:
    function = getattr(KERNEL, name)
    function.argtypes, function.restype = args, result


class Remote:
    def __init__(self, handle, data):
        self.handle, self.data = handle, data
        self.address = KERNEL.VirtualAllocEx(handle, None, len(data), 0x3000, 4)
        if not self.address or not KERNEL.WriteProcessMemory(handle, self.address, data, len(data), None):
            raise ct.WinError(ct.get_last_error())
    def __enter__(self):
        return self.address
    def __exit__(self, *_):
        KERNEL.VirtualFreeEx(self.handle, self.address, 0, 0x8000)


def require(hwnd, message, wparam=0, lparam=0):
    result = command(hwnd, message, wparam, lparam, timeout=30000)
    if result is None:
        raise RuntimeError(f'Windows message {message} timed out')
    return result


def system_load():
    times = [wt.FILETIME() for _ in range(3)]
    if not KERNEL.GetSystemTimes(*(ct.byref(v) for v in times)):
        raise ct.WinError(ct.get_last_error())
    return [(v.dwHighDateTime << 32) + v.dwLowDateTime for v in times]


def background_cpu():
    a = system_load()
    time.sleep(1.0)
    b = system_load()
    idle, kernel, user = [y-x for x, y in zip(a, b)]
    return round(100 * (1-idle/max(1, kernel+user)), 2)


for name, args, result in [
    ('GetMenu', [wt.HWND], wt.HMENU),
    ('GetSubMenu', [wt.HMENU,ct.c_int],wt.HMENU),
    ('GetMenuItemCount',[wt.HMENU],ct.c_int),
    ('GetMenuItemID',[wt.HMENU,ct.c_int],wt.UINT),
    ('GetMenuStringW',[wt.HMENU,wt.UINT,wt.LPWSTR,ct.c_int,wt.UINT],ct.c_int),
]:
    function=getattr(USER,name);function.argtypes,function.restype=args,result


def recent_command(window, filename):
    def visit(menu):
        for index in range(USER.GetMenuItemCount(menu)):
            submenu=USER.GetSubMenu(menu,index)
            if submenu:
                result=visit(submenu)
                if result is not None:return result
            value=ct.create_unicode_buffer(1024)
            USER.GetMenuStringW(menu,index,value,len(value),0x400)
            if filename in value.value:
                command_id=USER.GetMenuItemID(menu,index)
                if command_id != 0xffffffff:return command_id
        return None
    value=visit(USER.GetMenu(window))
    if value is None:raise RuntimeError('Original recent-file menu was not populated')
    return value


def run(name, info, template, scenario, trial_directory, matched=False, quiet_limit=15, reference_config=None):
    exe, profile, native_class = info
    configure('notex' if name == 'notex' else 'original', profile, matched, reference_config)
    file = None
    if template:
        file = trial_directory / template.name
        shutil.copyfile(template, file)
        with file.open('rb') as stream:
            while stream.read(4 * MIB):
                pass
    if file:
        if name == 'notex':
            units=list(struct.unpack('<'+'H'*(len(str(file).encode('utf-16-le'))//2),str(file).encode('utf-16-le')))
            (profile/'recent.json').write_text(json.dumps(dict(version=1,limit=10,paths=[units])),encoding='utf-8')
        else:
            xml=ET.parse(profile/'config.xml')
            for old_history in list(xml.getroot().findall('History')):xml.getroot().remove(old_history)
            history=ET.SubElement(xml.getroot(),'History',nbMaxFile='10',inSubMenu='no',customLength='-1')
            ET.SubElement(history,'File',filename=str(file))
            xml.write(profile/'config.xml',encoding='utf-8',xml_declaration=True)
    deadline=time.monotonic()+180
    ambient=background_cpu()
    while ambient>quiet_limit:
        if time.monotonic()>=deadline:
            raise RuntimeError(f'Background CPU stayed above {quiet_limit}%: {ambient}%')
        print(f'WAIT CPU {ambient}% before {scenario}/{name}',flush=True)
        time.sleep(3)
        ambient=background_cpu()
    system_before=system_load()
    launch = [str(exe), '-multiInst', '-nosession', '-noPlugin']
    if name == 'notex':
        launch += ['--profile', str(profile), '--']
    startup = subprocess.STARTUPINFO(dwFlags=subprocess.STARTF_USESHOWWINDOW, wShowWindow=4)
    start = time.perf_counter_ns()
    process = subprocess.Popen(launch, cwd=exe.parent, startupinfo=startup)
    window = editor = None
    try:
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            window = window or find_window(process.pid, native_class)
            editor = find_window(process.pid, 'Scintilla', window) if window else None
            if editor and command(editor, GET_LENGTH) == 0:
                break
            if process.poll() is not None:
                raise RuntimeError(f'{name} exited before ready')
            time.sleep(.002)
        else:
            raise RuntimeError(f'{name} startup timeout')
        ready_ms = (time.perf_counter_ns()-start)/1e6
        handle = int(process._handle)
        if require(editor, GET_STYLE_BACKGROUND, 32) != 0xffffff or require(editor, GET_WRAP_MODE) != 0:
            raise RuntimeError('Expected light theme and wrapping disabled')
        opened_ms = colour_ms = literal_ms = regex_ms = saved_ms = None
        after_literal_private = after_regex_private = edited_private = edited_working = None
        expected = template.stat().st_size if template else 0
        if file:
            command_id=9000 if name=='notex' else recent_command(window,file.name)
            begin=time.perf_counter_ns()
            if not USER.PostMessageW(window,0x111,command_id,0):
                raise ct.WinError(ct.get_last_error())
            deadline=time.monotonic()+30
            while time.monotonic()<deadline:
                editor=find_window(process.pid,'Scintilla',window)
                if editor and command(editor,GET_LENGTH)==expected and command(editor,GET_CHAR,expected-1)==10:
                    break
                time.sleep(.002)
            else:raise RuntimeError(f'{name} recent-file open failed')
            opened_ms=(time.perf_counter_ns()-begin)/1e6
        time.sleep(.75)
        private, working, peak, cpu_ms = process_usage(handle)
        if scenario in ('cpp', 'python', 'html'):
            wanted = {'cpp': 3, 'python': 2, 'html': 4}[scenario]
            if require(editor, GET_LEXER) != wanted:
                raise RuntimeError('Expected built-in lexer not selected')
            for property_name in (b'fold', b'fold.compact'):
                with Remote(handle,property_name+b'\0') as key, Remote(handle,b'1\0') as value:
                    require(editor,4004,key,value)
                    if require(editor,4010,key,0)!=1:
                        raise RuntimeError('Matched folding property was not applied')
            begin = time.perf_counter_ns()
            require(editor, COLOURISE, 0, -1)
            colour_ms = (time.perf_counter_ns()-begin)/1e6
            data = template.read_bytes()
            checks = ([(data.index(b'return'),5),(data.rindex(b'//'),2)] if scenario == 'cpp' else
                      [(0,5),(data.rindex(b'#'),1)] if scenario == 'python' else
                      [(1,1),(data.rindex(b'/div')+1,1)])
            for position, style in checks:
                if require(editor, GET_STYLE, position) != style:
                    raise RuntimeError(f'Incomplete syntax styling at {position}')
        if scenario.startswith('plain_'):
            for label, pattern, flags in [('literal',b'__NOTEX_BENCH_NEEDLE__',0),
                                           ('regex',b'__NOTEX_[A-Z]+_NEEDLE__',0x200000)]:
                samples = []
                with Remote(handle, pattern+b'\0') as pointer:
                    for _ in range(3):
                        require(editor, 2190, 0)  # SCI_SETTARGETSTART
                        require(editor, 2192, expected)
                        require(editor, 2198, flags)
                        begin = time.perf_counter_ns()
                        found = require(editor, 2197, len(pattern), pointer)
                        samples.append((time.perf_counter_ns()-begin)/1e6)
                        if found != expected-len(b'__NOTEX_BENCH_NEEDLE__\n'):
                            raise RuntimeError(f'{label} search returned {found}')
                if label == 'literal':
                    literal_ms = statistics.median(samples)
                    after_literal_private=process_usage(handle)[0]
                else:
                    regex_ms = statistics.median(samples)
                    after_regex_private=process_usage(handle)[0]
            appended = b'benchmark saved bytes\n'
            require(editor, 2025, expected)
            with Remote(handle, appended+b'\0') as pointer:
                require(editor, 2001, len(appended), pointer)
            edited_private,edited_working,_,_=process_usage(handle)
            begin = time.perf_counter_ns()
            save_command=102 if name=='notex' else 41006
            if not USER.PostMessageW(window,0x111,save_command,0):
                raise ct.WinError(ct.get_last_error())
            deadline=time.monotonic()+30
            while time.monotonic()<deadline:
                try:
                    committed=file.stat().st_size==expected+len(appended)
                except FileNotFoundError:
                    committed=False  # Replacement may briefly remove the old directory entry.
                if committed and command(editor,2159)==0:
                    break
                time.sleep(.002)
            else:raise RuntimeError(f'{name} save command did not commit fixture')
            saved_ms = (time.perf_counter_ns()-begin)/1e6
            digest = sha256()
            with template.open('rb') as stream:
                while block := stream.read(4*MIB):
                    digest.update(block)
            digest.update(appended)
            if sha256(file.read_bytes()).digest() != digest.digest() or require(editor, GET_LENGTH) != expected+len(appended):
                raise RuntimeError('Saved bytes differ from editor content')
        technology=require(editor,2631)
        font_size_hundredths=require(editor,2062,32)
        if matched and (technology!=0 or font_size_hundredths!=1100):
            raise RuntimeError(f'Unmatched renderer/font: {name}, {technology}, {font_size_hundredths}')
        post_private, post_working, post_peak, post_cpu = process_usage(handle)
        system_after=system_load()
        idle,kernel,user=[b-a for a,b in zip(system_before,system_after)]
        total=max(1,kernel+user)
        external_cpu=max(0,min(100,100*(kernel+user-idle-post_cpu*10000)/total))
        return dict(ready_ms=ready_ms, open_ms=opened_ms, private_mib=private,
                    working_mib=working, peak_working_mib=peak, cpu_ms=cpu_ms,
                    style_ms=colour_ms, literal_search_ms=literal_ms, regex_search_ms=regex_ms,
                    save_ms=saved_ms, final_private_mib=post_private, final_working_mib=post_working,
                    final_peak_working_mib=post_peak, final_cpu_ms=post_cpu, background_cpu_pct=ambient,technology=technology,font_size_hundredths=font_size_hundredths,external_cpu_pct=external_cpu,after_literal_private_mib=after_literal_private,after_regex_private_mib=after_regex_private,edited_private_mib=edited_private,edited_working_mib=edited_working)
    finally:
        if process.poll() is None and window:
            USER.PostMessageW(window, 0x0010, 0, 0)
            try:
                process.wait(timeout=6)
            except subprocess.TimeoutExpired:
                pass
        if process.poll() is None:
            process.kill()
            process.wait()


def summarize(rows):
    output = {}
    for row in rows:
        output.setdefault(row['scenario'], {}).setdefault(row['editor'], []).append(row)
    for scenario, series in output.items():
        for name, samples in series.items():
            cells = {'n': len(samples), 'bytes': samples[0]['bytes'], 'technology':sorted(set(x['technology'] for x in samples)), 'font_size_hundredths':sorted(set(x['font_size_hundredths'] for x in samples))}
            for metric in ('ready_ms','open_ms','private_mib','working_mib','peak_working_mib','cpu_ms','style_ms','literal_search_ms','regex_search_ms','save_ms','final_private_mib','final_working_mib','final_peak_working_mib','final_cpu_ms','background_cpu_pct','external_cpu_pct','after_literal_private_mib','after_regex_private_mib','edited_private_mib','edited_working_mib'):
                values = sorted(row[metric] for row in samples if row[metric] is not None)
                if values:
                    cells[metric] = dict(median=round(statistics.median(values), 3),
                                         p90=round(values[math.ceil(len(values) * .9) - 1], 3),
                                         min=round(values[0], 3), max=round(values[-1], 3))
            series[name] = cells
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--upstream', type=Path, required=True)
    parser.add_argument('--notex', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--rounds', type=int, default=8)
    parser.add_argument('--quiet-limit',type=float,default=15)
    parser.add_argument('--reference-config',type=Path,help='Full clean reference template for older hosts')
    parser.add_argument('--matched', action='store_true', help='Match GDI rendering and Consolas 11 before startup')
    parser.add_argument('--scenario', action='append', choices=('empty','plain_10_MiB','plain_100_MiB','cpp','python','html'))
    args = parser.parse_args()
    if os.name != 'nt' or ct.sizeof(ct.c_void_p) != 8:
        parser.error('Use Windows x64 Python')
    canonical = Path(__file__).resolve().parents[1] / 'target/release/NoteX.exe'
    if args.notex.resolve() != canonical:
        parser.error('Use the canonical local release executable')
    if args.rounds < 1:
        parser.error('rounds must be positive')
    root = args.output.resolve()
    root.mkdir(parents=True, exist_ok=False)
    files = fixtures(root)
    editors = prepare(root, args.upstream.resolve(), args.notex.resolve(), args.matched)
    sources = {name:dict(path=str(v[0]),bytes=v[0].stat().st_size,sha256=sha256(v[0].read_bytes()).hexdigest()) for name,v in editors.items()}
    fixture_hashes = {k:sha256(v.read_bytes()).hexdigest() for k,v in files.items() if v}
    rows=[]
    rejected=[]
    for scenario, fixture in files.items():
        if args.scenario and scenario not in args.scenario:
            continue
        print(scenario+': warm-up',flush=True)
        for name, config in editors.items():
            folder=root/(scenario+'-warm-'+name);folder.mkdir()
            run(name,config,fixture,scenario,folder,args.matched,args.quiet_limit,args.reference_config)
        for trial in range(args.rounds):
            order=list(editors)
            if trial%2:order.reverse()
            for attempt in range(4):
                pair=[]
                for name in order:
                    folder=root/(scenario+'-'+str(trial)+'-'+str(attempt)+'-'+name);folder.mkdir()
                    values=run(name,editors[name],fixture,scenario,folder,args.matched,args.quiet_limit,args.reference_config)
                    pair.append(dict(scenario=scenario,editor=name,trial=trial+1,bytes=fixture.stat().st_size if fixture else 0,**values))
                if all(x['external_cpu_pct']<=20 for x in pair):
                    rows.extend(pair)
                    break
                rejected.extend(pair)
                (root/'rejected.json').write_text(json.dumps(rejected,indent=2),encoding='utf-8')
                print(f'RETRY {scenario}/{trial+1}: external CPU exceeded 20%',flush=True)
            else:raise RuntimeError('Four paired attempts exceeded external CPU budget')
            with (root/'raw.csv').open('w',newline='',encoding='utf-8') as output:
                writer=csv.DictWriter(output,fieldnames=rows[0].keys());writer.writeheader();writer.writerows(rows)
            print(f'{scenario}: {trial+1}/{args.rounds}',flush=True)
        report=dict(harness_sha256=sha256(Path(__file__).read_bytes()).hexdigest(),reference_config_sha256=sha256(args.reference_config.read_bytes()).hexdigest() if args.reference_config else None,platform=platform.platform(),sources=sources,fixture_sha256=fixture_hashes,
                    quiet_cpu_limit=args.quiet_limit,external_cpu_limit=20,rejected_pairs=len(rejected)//2,matched_gdi_consolas_11=args.matched,rounds=args.rounds,scenarios=summarize(rows),
                    method='Plugins/session restore/wrapping disabled; light theme; 750ms settle; warm filesystem cache; opening/saving via posted menu commands (private preloaded history); completion checked from editor/file state; one warm-up per scenario/editor then alternating order. Search is median of 3 calls/trial. Save verified by SHA-256. Native messages bounded at 30s. Memory is per-process private commit and working set, not whole-system memory. CPU sampled for 1s before launch; waits up to 180s for <=quiet limit. Paired trials with >20% external CPU during workload are retried (max 4), recorded separately; no speed-based outlier removal. C++/Python/HTML styling forced over entire file with fold=1 and fold.compact=1 in both hosts.')
        (root/'summary.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
    assert all(sha256(files[k].read_bytes()).hexdigest()==v for k,v in fixture_hashes.items())
    assert sources['notex']['sha256']==sha256(canonical.read_bytes()).hexdigest()
    print('PASS fixture/source integrity and all performance API assertions',flush=True)


if __name__ == '__main__':
    main()
