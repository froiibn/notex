"""Windows x64 file-menu and explicit old-host session acceptance.

Requires the private FileMenuProbe and existing DocumentProbe DLLs. All files,
profiles and PDFs are fresh children of --root; no user's install is removed.
"""
import argparse, ctypes, hashlib, json, os, re, shutil, subprocess, uuid
from pathlib import Path
from xml.etree import ElementTree as ET
from time import sleep, monotonic
from document_compat_compare import read_log, read_original_xml

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('--root',type=Path,required=True)
    ap.add_argument('--reference-root',type=Path,required=True)
    ap.add_argument('--notex',type=Path,required=True)
    ap.add_argument('--single',choices=['print','print-range','print-selection','print-now','page-setup'])
    a=ap.parse_args();base=a.root.resolve();ref=a.reference_root.resolve();exe=a.notex.resolve()
    root=base/('run-'+uuid.uuid4().hex);root.mkdir(parents=True)
    reference=root/'reference-menu';(reference/'plugins/FileMenuProbe').mkdir(parents=True)
    for name in ['notepad++.exe','langs.model.xml','stylers.model.xml','doLocalConf.xml']:
        shutil.copyfile(ref/'reference'/name,reference/name)
    shutil.copyfile(base/'FileMenuProbe.dll',reference/'plugins/FileMenuProbe/FileMenuProbe.dll')
    # Never print to an unapproved physical/default device on another machine.
    size=ctypes.c_ulong(0);spool=ctypes.WinDLL('winspool.drv')
    spool.GetDefaultPrinterW(None,ctypes.byref(size));printer=ctypes.create_unicode_buffer(size.value)
    assert spool.GetDefaultPrinterW(printer,ctypes.byref(size)) and printer.value=='Microsoft Print to PDF',printer.value
    results=[]
    data=b'first line\r\nsecond line\r\n'
    def launch(args,env,log):
        p=subprocess.Popen(args,env=env,cwd=root)
        try:
            waiting_on_system_print=env.get('NOTEX_MENU_MODE','').startswith('print')
            try:p.wait(timeout=120 if a.single or waiting_on_system_print else 30)
            except subprocess.TimeoutExpired:
                if log.exists():print(log.read_text(),flush=True)
                raise
            assert p.returncode==0,(args,p.returncode,log.read_text() if log.exists() else 'no log')
            assert log.exists(),str(log)
            return log.read_text()
        finally:
            if p.poll() is None:p.kill();p.wait()
    def run(label,mode,response='accept',target='destination.txt',seed_recent=False,payload=None,original=False):
        folder=root/label;profile=folder/'profile';profile.mkdir(parents=True)
        source=folder/'원본 🦀 & source.txt';source.write_bytes(data if payload is None else payload)
        other=folder/'other.txt';other.write_bytes(b'other\r\n')
        destination=folder/target
        if target=='same.txt':destination=source
        if target=='case.txt':destination=source.with_name(source.name.upper())
        if 'replace' in label:destination.write_bytes(b'previous target\r\n')
        if mode=='save-readonly':assert ctypes.windll.kernel32.SetFileAttributesW(str(source),1)
        if seed_recent:
            units=lambda p:[int.from_bytes(str(p).encode('utf-16le')[i:i+2],'little') for i in range(0,len(str(p).encode('utf-16le')),2)]
            paths=[other,source]
            if 'missing' in label:paths.insert(0,folder/'missing.txt')
            (profile/'recent.json').write_text(json.dumps({'version':1,'limit':10,'paths':[units(p) for p in paths]}))
        log=folder/'probe.log';env=os.environ.copy()
        env.update(NOTEX_MENU_MODE=mode,NOTEX_MENU_RESPONSE=response,NOTEX_MENU_DEST=str(destination),NOTEX_MENU_LOG=str(log),NOTEX_MENU_OTHER=str(other))
        args=[str(exe),'--multi-instance','--no-session','--profile',str(profile),'--plugin',str(base/'FileMenuProbe.dll')]
        if original:
            env['NOTEX_MENU_ORIGINAL']='1'
            shutil.copyfile(ref/'original/warmup/profile/config.xml',profile/'config.xml')
            args=[str(reference/'notepad++.exe'),'-multiInst','-nosession','-noUpdater',f'-settingsDir={profile}']
        if mode!='load-session':args.append(str(source))
        if mode.startswith('print'):print('WAIT_SYSTEM_PRINT:',label,flush=True)
        output=launch(args,env,log)
        assert 'PASS complete' in output,(label,output)
        result={'case':label,'log':output,'profile':str(profile),'source':str(source),'destination':str(destination)}
        results.append(result);print('PASS:',label,flush=True)
        return source,destination,other,result
    def import_session(host,xml,label,startup=False):
        folder=root/label;profile=folder/'profile';profile.mkdir(parents=True)
        log=folder/'probe.log';env=os.environ.copy();env.update(NOTEX_DOC_MODE='session-read',NOTEX_DOC_LOG=str(log))
        if host=='original':
            args=[str(ref/'reference/notepad++.exe'),'-multiInst','-noUpdater',f'-settingsDir={profile}']
            if startup:
                shutil.copyfile(xml,profile/'session.xml')
                config=ET.parse(ref/'original/warmup/profile/config.xml');gui=config.getroot().find('GUIConfigs')
                gui.find("GUIConfig[@name='RememberLastSession']").text='yes'
                backup=gui.find("GUIConfig[@name='Backup']")
                backup.attrib.update(action='0',useCustumDir='no',dir='',isSnapshotMode='yes',snapshotBackupTiming='7000')
                config.write(profile/'config.xml',encoding='utf-8',xml_declaration=True);env['NOTEX_DOC_STARTUP']='1'
            else:args+=['-nosession','-openSession',str(xml)]
        else:args=[str(exe),'--multi-instance','--no-session','--profile',str(profile),'--plugin',str(ref/'DocumentProbe.dll'),'-openSession',str(xml)]
        launch(args,env,log);return read_log(log)
    if a.single:
        run('single-'+a.single,a.single,target='output.pdf',payload=b'first line\r\n'+b'Long line for pagination.\r\n'*180)
        return
    for dialect in ['modern','legacy']:
        for dirty in [False,True]:
            label='session-'+dialect+('-dirty' if dirty else '')
            source,xml,_,result=run(label,label,target='export.xml')
            assert source.read_bytes()==data
            xmltext=xml.read_text(encoding='utf-8')
            assert ('&#xD83E;&#xDD80;' if dialect=='legacy' else '&#x1F980;') in xmltext
            assert len(read_original_xml(xml).findall('.//File'))==2
            imported=import_session('notex',xml,label+'-notex')
            expected=(data+(b'!' if dirty else b'')).hex()
            assert imported['before']==expected and imported['second']==expected and imported['shared']=='1' and imported['bookmark']==str(1<<20),imported
            result['notex_import']=imported
            if dialect=='legacy':
                original=import_session('original',xml,label+'-original',startup=dirty)
                assert original['before']==expected and original['second']==expected and original['shared']=='1' and original['bookmark']==str(1<<20),original
                result['original_import']=original
            else:
                subprocess.run([str(ref/'SessionXmlReference.exe'),str(xml),str(source)],check=True)
    # The dialog receives an existing session, rather than a test-only API import.
    # The legacy host can consume its recovery backup during startup. Exercise
    # the menu with the untouched modern export, not a consumed handoff file.
    imported_xml=root/'session-modern-dirty/export.xml'
    _,_,_,loaded=run('load-session-menu','load-session',target=str(imported_xml))
    assert 'after='+(data+b'!').hex() in loaded['log']
    source,_,_,_=run('new','new');assert source.read_bytes()==data
    for response in ['accept','cancel']:
        source,_,_,opened=run('open-'+response,'open',response,target='other.txt')
        assert 'after='+(b'other\r\n' if response=='accept' else data).hex() in opened['log']
    for mode in ['save-as','save-copy']:
        for response in ['accept','cancel']:
            source,dest,_,result=run(mode+'-'+response,mode,response)
            assert source.read_bytes()==data
            if response=='accept':assert dest.read_bytes()==data+b'!'
            else:assert not dest.exists()
        for response in ['accept','no']:
            source,dest,_,result=run(mode+'-replace-'+response,mode,response)
            assert source.read_bytes()==data
            assert dest.read_bytes()==(data+b'!' if response=='accept' else b'previous target\r\n')
        source,dest,_,result=run(mode+'-same-source',mode,target='same.txt')
        assert source.read_bytes()==data+(b'!' if mode=='save-as' else b'')
    for mode in ['save','save-locked','save-readonly']:
        source,_,_,_=run(mode,mode)
        assert source.read_bytes()==data+(b'!' if mode=='save' else b'')
        if mode=='save-readonly':ctypes.windll.kernel32.SetFileAttributesW(str(source),128)
    for response in ['accept','no','cancel']:
        source,_,_,_=run('close-dirty-'+response,'close-dirty',response)
        assert source.read_bytes()==data+(b'!' if response=='accept' else b'')
    for mode,response in [('close-others','accept'),('close-others','no'),('close-others','cancel'),('close-unchanged','accept'),('close-unpinned','accept'),('close-above','accept'),('close-below','accept'),('close-all-cancel','cancel')]:
        source,_,_,_=run(mode+'-'+response,mode,response)
        assert source.read_bytes()==data+(b'!' if mode=='close-others' and response=='accept' else b'')
    source,dest,other,_=run('save-all','save-all')
    assert source.read_bytes()==data+b'!' and other.read_bytes()==b'other\r\n!'
    for label,response,target in [('rename-vacant','accept','renamed.txt'),('rename-case','accept','case.txt'),('rename-cancel','cancel','renamed.txt'),('rename-replace','accept','renamed.txt'),('rename-replace-no','no','renamed.txt')]:
        source,dest,_,result=run(label,'rename',response,target)
        if response=='accept':assert not source.exists() or str(source).lower()==str(dest).lower();assert dest.read_bytes()==data
        else:assert source.read_bytes()==data
        if response=='no':assert dest.read_bytes()==b'previous target\r\n'
    for response in ['no','accept']:
        source,dest,_,result=run('recycle-'+response,'recycle',response)
        assert source.exists()==(response=='no')
        if source.exists():assert source.read_bytes()==data
        else:
            restored=subprocess.check_output(['pwsh','-NoProfile','-File',str(Path(__file__).with_name('restore_private_recycle.ps1')),'-CaseDirectory',str(source.parent)],text=True)
            assert source.read_bytes()==data;result['recycle_restore']=restored.strip()
    for label in ['recent','recent-missing']:
        source,_,other,result=run(label,'recent',seed_recent=True)
        assert json.loads((Path(result['profile'])/'recent.json').read_text())['paths']==[]
        assert source.read_bytes()==data and other.read_bytes()==b'other\r\n'
    for response in ['accept','no','cancel']:
        source,_,_,_=run('reload-'+response,'reload',response)
        assert source.read_bytes()==data
        source,_,_,_=run('original-reload-'+response,'reload',response,original=True)
        assert source.read_bytes()==data
    for response in ['accept','no','cancel']:
        source,_,_,result=run('exit-'+response,'exit',response)
        assert source.read_bytes()==data+(b'!' if response=='accept' else b'')
        if response!='cancel':assert 'PASS shutdown' in result['log']
    printdata=b'first line\r\n'+b'Long line for pagination.\r\n'*180
    for mode in ['print','print-range','print-selection','print-now','page-setup']:
        for response in (['accept','cancel'] if mode!='print-now' else ['accept']):
            source,pdf,_,result=run(mode+'-'+response,mode,response,target='output.pdf',payload=printdata)
            assert source.read_bytes()==printdata
            if mode!='page-setup' and response=='accept':
                deadline=monotonic()+10
                while (not pdf.exists() or pdf.stat().st_size<100) and monotonic()<deadline:sleep(.1)
                assert pdf.read_bytes().startswith(b'%PDF-'),str(pdf)
                result['pdf_bytes']=pdf.stat().st_size
                info=subprocess.check_output(['pdfinfo',str(pdf)],text=True)
                pages=int(re.search(r'^Pages:\s+(\d+)',info,re.M)[1]);result['pdf_pages']=pages
                assert pages==1 if mode in ['print-selection','print-range'] else pages>1,(mode,pages)
            else:assert not pdf.exists()
    report={'version':'0.1.11','architecture':'Windows x64','unc':'deferred by user','root':str(root),'notex_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'passed':len(results),'results':results}
    (base/'file-menu-acceptance.json').write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8')
    print('PASS:',len(results),'file-menu combinations',flush=True)

if __name__=='__main__':main()
