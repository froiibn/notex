"""Isolated x64 original-host/notex differential probe; no user profiles touched."""
import argparse, ctypes, hashlib, json, os, re, subprocess, shutil
from pathlib import Path
from xml.etree import ElementTree as ET
from xml.sax.saxutils import escape

def read_log(path):
    return dict(line.split('=',1) for line in path.read_text().splitlines() if '=' in line)

def read_original_xml(path):
    # The legacy exporter writes UTF-16 surrogate references for supplementary
    # path characters. Normalize pairs only in this inspection copy; the host
    # import below still receives the original, unmodified XML file.
    def pair(match):
        high,low=(int(value,16) for value in match.groups())
        if 0xD800<=high<=0xDBFF and 0xDC00<=low<=0xDFFF:
            return chr(0x10000+((high-0xD800)<<10)+(low-0xDC00))
        return match.group(0)
    return ET.ElementTree(ET.fromstring(re.sub(r'&#x([0-9a-fA-F]{4});&#x([0-9a-fA-F]{4});',pair,path.read_text(encoding='utf-8-sig'))))

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--root',type=Path,required=True);ap.add_argument('--notex',type=Path,required=True)
    a=ap.parse_args();root=a.root.resolve();dll=root/'DocumentProbe.dll'
    hosts={'original':root/'reference/notepad++.exe','notex':a.notex.resolve()}
    results=[]
    def run(host,label,path,mode='read',session=None,xml=None,startup_snapshot=False):
        folder=root/host/label;folder.mkdir(parents=True,exist_ok=True)
        (folder/'profile').mkdir(exist_ok=True)
        if startup_snapshot:
            if host=='original':
                # The old host can consume a referenced recovery file. Give it
                # private copies so subsequent recovery probes retain their input.
                content=session.read_text(encoding='utf-8-sig')
                backups=folder/'profile/backup';backups.mkdir(exist_ok=True)
                paths={file.get(key) for file in read_original_xml(session).findall('.//File') for key in ['backupFilePath','notexCloneBackup'] if file.get(key)}
                for backup in paths:
                    target=backups/Path(backup).name;shutil.copyfile(backup,target)
                    content=content.replace(escape(backup,{'"':'&quot;'}),escape(str(target),{'"':'&quot;'}))
                (folder/'profile/session.xml').write_text(content,encoding='utf-8')
            else:
                mirror=folder/'profile/legacy-recovery';(mirror/'backup').mkdir(parents=True,exist_ok=True)
                recovery=read_original_xml(session);recovery.getroot().set('notexRecoveryMirror','1')
                for file in recovery.findall('.//File'):
                    backup=file.get('backupFilePath')
                    if backup:
                        dest=mirror/'backup'/Path(backup).name;shutil.copyfile(backup,dest);file.set('backupFilePath',str(dest))
                recovery.write(mirror/'session.xml',encoding='utf-8',xml_declaration=True)
                (mirror/'notex-recovery.marker').write_bytes(b'notex legacy recovery 1\n')
                (folder/'profile/session.json').write_bytes(b'{corrupt')
            config=ET.parse(root/'original/warmup/profile/config.xml')
            gui=config.getroot().find('GUIConfigs')
            for name in ['RememberLastSession','Backup']:
                node=gui.find(f"GUIConfig[@name='{name}']")
                if node is None:node=ET.SubElement(gui,'GUIConfig',name=name)
                if name=='RememberLastSession':node.text='yes'
                else:node.attrib.update(action='0',useCustumDir='no',dir='',isSnapshotMode='yes',snapshotBackupTiming='7000')
            config.write(folder/'profile/config.xml',encoding='utf-8',xml_declaration=True)
        log=folder/'probe.log';env=os.environ.copy();env.update(NOTEX_DOC_MODE=mode,NOTEX_DOC_LOG=str(log),NOTEX_DOC_XML=str(xml or folder/'session.xml'))
        if startup_snapshot:env['NOTEX_DOC_STARTUP']='1'
        args=[str(hosts[host])]
        if host=='notex':args+=['--multi-instance','--profile',str(folder/'profile'),'--plugin',str(dll)]+([] if startup_snapshot else ['--no-session'])
        else:args+=['-multiInst','-noUpdater',f'-settingsDir={folder / "profile"}']+([] if startup_snapshot else ['-nosession'])
        if session and not startup_snapshot:args+=['-openSession',str(session)]
        elif path:args+=[str(path)]
        p=subprocess.Popen(args,env=env,cwd=root)
        try:
            try:p.wait(timeout=18)
            except subprocess.TimeoutExpired:
                from native_app_smoke import windows,user32
                for window in windows(p):
                    for h in [window]+windows(p,parent=window):
                        text=ctypes.create_unicode_buffer(1024);cls=ctypes.create_unicode_buffer(80)
                        user32.GetWindowTextW(h,text,len(text));user32.GetClassNameW(h,cls,len(cls))
                        print('TIMEOUT UI:',h,cls.value,text.value,flush=True)
                raise
            if p.returncode!=0 or not log.exists():raise AssertionError((host,label,p.returncode,'missing probe output'))
            return read_log(log)
        finally:
            if p.poll() is None:p.kill();p.wait()
    # Let the original write its complete default configuration, rather than
    # testing startup against a fabricated partial legacy config.
    run('original','warmup',None,'warmup')
    cases=[('utf8','한글🙂\r\nA\0B\n'.encode()),('utf8bom',b'\xef\xbb\xbf'+'한글🙂\r\n'.encode()),
        ('utf16le',b'\xff\xfe'+'한글🙂\0\r\n'.encode('utf-16le')),('utf16be',b'\xfe\xff'+'한글🙂\0\r\n'.encode('utf-16be')),
        ('cp949',('한글 문서 호환 검사입니다.\r\n'*40).encode('cp949')),
        ('cp1251.xml',('<?xml version="1.0" encoding="windows-1251"?><x>Привет</x>\r\n').encode('cp1251')),
        ('mixed-eol',b'a\r\nb\nc\rd\x00e'),('empty',b''),('hidden',b'original\r\n'),('system',b'original\r\n'),('readonly',b'original\r\n'),('locked',b'unchanged\r\n')]
    for label,data in cases:
        observations={};saved={};attrs={}
        for host in hosts:
            folder=root/host/label;folder.mkdir(parents=True,exist_ok=True)
            path=folder/('한글 🦀 & % # '+label+('.xml' if label.endswith('.xml') else '.txt'));path.write_bytes(data)
            flag={'hidden':2,'system':4,'readonly':1}.get(label,0)
            if flag and not ctypes.windll.kernel32.SetFileAttributesW(str(path),flag):raise ctypes.WinError()
            observations[host]=run(host,label,path,'read' if label=='readonly' else ('failed-save' if label=='locked' else 'save'))
            saved[host]=path.read_bytes().hex();attrs[host]=ctypes.windll.kernel32.GetFileAttributesW(str(path))&7
            if flag:ctypes.windll.kernel32.SetFileAttributesW(str(path),128)
        equal=observations['original']==observations['notex'] and saved['original']==saved['notex'] and attrs['original']==attrs['notex']
        data_equal=saved['original']==saved['notex'] and observations['original']['before']==observations['notex']['before']
        results.append({'case':label,'equal':equal,'data_equal':data_equal,'observations':observations,'saved':saved,'attributes':attrs})
    # Export with cloned views from each host, then import in the other host.
    for mode in ['copy','save-as']:
        observed={};outputs={}
        data=b'\xfe\xff'+'source 한글\0\r\n'.encode('utf-16be')
        for host in hosts:
            folder=root/host/mode;folder.mkdir(parents=True,exist_ok=True)
            path=folder/'source.txt';path.write_bytes(data);destination=folder/'다른 이름 & copy.txt'
            observed[host]=run(host,mode,path,mode,xml=destination)
            outputs[host]=destination.read_bytes().hex()
            assert path.read_bytes()==data
        ok=observed['original']==observed['notex'] and outputs['original']==outputs['notex'] and observed['notex']['active_destination']==str(int(mode=='save-as'))
        results.append({'case':mode,'equal':ok,'observations':observed,'saved':outputs})
    source=root/'세션 & % source.txt';source.write_bytes(b'session source\r\n')
    for exporter,importer in [('original','notex'),('notex','original')]:
        xml=root/f'export-{exporter}.xml'
        exported=run(exporter,'session-export',source,'session-export',xml=xml)
        imported=run(importer,'session-from-'+exporter,None,'session-read',session=xml)
        ok=exported.get('exported')!='0' and imported['before']==source.read_bytes().hex() and imported.get('shared')=='1' and imported.get('bookmark')==str(1<<20)
        results.append({'case':exporter+'-session-to-'+importer,'equal':ok,'exported':exported,'imported':imported,'records':len(read_original_xml(xml).findall('.//File'))})
    xml=root/'export-notex-dirty.xml'
    exported=run('notex','session-dirty-export',source,'session-dirty-export',xml=xml)
    imported=run('original','session-from-notex-dirty',None,'session-read',session=xml,startup_snapshot=True)
    ok=imported['before']==(source.read_bytes()+b'!').hex() and imported.get('second')==imported['before'] and imported.get('encoding')=='4' and imported.get('shared')=='1' and imported.get('bookmark')==str(1<<20)
    results.append({'case':'notex-dirty-session-to-original','equal':ok,'exported':exported,'imported':imported})
    restored=run('notex','corrupt-json-startup',None,'session-read',session=xml,startup_snapshot=True)
    results.append({'case':'notex-corrupt-json-startup','equal':restored['before']==(source.read_bytes()+b'!').hex() and restored.get('shared')=='1' and restored.get('bookmark')==str(1<<20),'restored':restored})
    for case in results:
        case['accepted']=case['equal']
        if case['case']=='mixed-eol' and not case['equal']:
            original=dict(case['observations']['original']);port=dict(case['observations']['notex'])
            mode=(original.pop('encoding'),port.pop('encoding'),original.pop('codepage'),port.pop('codepage'))
            case['accepted']=mode==('0','4','0','65001') and original==port and case['data_equal'] and case['attributes']['original']==case['attributes']['notex']
            case['policy_difference']='Unmarked ASCII with NUL: original ANSI; notex UTF-8. Exact fixture bytes and save/undo states preserved; metadata is not identical.'
    # The default current-host format retains standard scalar references.
    # Explicit old-host export is exercised through the real Save Session
    # dialog by file_menu_acceptance.py, including clean and dirty clones.
    source=root/'세션 🦀 & % source.txt';source.write_bytes(b'session source\r\n')
    nonbmp=[]
    for exporter,importer in [('original','notex'),('notex','original')]:
        xml=root/f'nonbmp-{exporter}.xml'
        run(exporter,'nonbmp-export',source,'session-export',xml=xml)
        imported=run(importer,'nonbmp-from-'+exporter,None,'session-read',session=xml)
        nonbmp.append({'direction':exporter+'-to-'+importer,'equal':imported['before']==source.read_bytes().hex() and imported.get('shared')=='1','imported':imported})
    assert nonbmp[0]['equal'],'Original surrogate-path import regressed'
    report={'results':results,'passed':sum(r['equal'] for r in results),'accepted':sum(r['accepted'] for r in results),'total':len(results),'supplementary_path_probes':nonbmp,'unc':'not available (user confirmed no share)','original_sha256':hashlib.sha256(hosts['original'].read_bytes()).hexdigest(),'notex_sha256':hashlib.sha256(hosts['notex'].read_bytes()).hexdigest()}
    (root/'differential.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8')
    for r in results:print(('PASS' if r['equal'] else 'DIFFERENCE')+': '+r['case'])
    print(f'{report["passed"]}/{report["total"]} exact comparisons')
    for r in nonbmp:print(('PASS' if r['equal'] else 'DEFAULT FORMAT DIFFERENCE (use Original 8.4.x XML option)')+': supplementary path '+r['direction'])
    assert report['accepted']==report['total'],[r['case'] for r in results if not r['accepted']]

if __name__=='__main__':main()
