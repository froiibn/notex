"""Compare private Windows x64 instances; never touch the installed host profile."""
import argparse, hashlib, json, os, shutil, subprocess, uuid, tomllib
from xml.etree import ElementTree as ET
from pathlib import Path

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('--root',type=Path,required=True)
    ap.add_argument('--notex',type=Path,required=True)
    ap.add_argument('--reference-root',type=Path,required=True)
    ap.add_argument('--mode',choices=['all','windows','tray','clipboard','theme'],default='all')
    a=ap.parse_args();base=a.root.resolve();root=base/('run-'+uuid.uuid4().hex);root.mkdir(parents=True)
    reference=root/'reference';(reference/'plugins/ShellProbe').mkdir(parents=True)
    for name in ['notepad++.exe','langs.model.xml','stylers.model.xml','doLocalConf.xml']:
        shutil.copyfile(a.reference_root/'reference'/name,reference/name)
    shutil.copyfile(base/'ShellProbe.dll',reference/'plugins/ShellProbe/ShellProbe.dll')
    template=base/'original-template/config.xml'
    if not template.exists():
        template.parent.mkdir(exist_ok=True)
        env=os.environ.copy();env.update(NOTEX_SHELL_MODE='profile',NOTEX_SHELL_LOG=str(base/'profile.log'))
        p=subprocess.Popen([str(reference/'notepad++.exe'),'-multiInst','-nosession','-noUpdater',f'-settingsDir={template.parent}'],env=env)
        try:
            assert p.wait(timeout=35)==0 and template.exists(),'Original default profile generation failed'
        finally:
            if p.poll() is None:p.kill();p.wait()
    results=[]
    def run(host,mode,tray=0,dark=False,partial=False,override=None):
        label=f'{host}-{mode}-{tray}-{int(dark)}-'+('partial' if partial else 'legacy')+('override' if override is not None else '')
        folder=root/label;profile=folder/'profile';profile.mkdir(parents=True)
        source=folder/'한글 🦀 shell.txt';source.write_bytes(b'seed\n');log=folder/'probe.log'
        config=ET.parse(template);gui=config.getroot().find('GUIConfigs')
        tray_value=('yes' if tray==1 else 'no') if host=='original' and tray in [0,1] else str(tray)
        for name,value in [('TrayIcon',tray_value),('RememberLastSession','no')]:
            node=gui.find(f"GUIConfig[@name='{name}']")
            if node is None:node=ET.SubElement(gui,'GUIConfig',name=name)
            node.text=value
        node=gui.find("GUIConfig[@name='DarkMode']")
        if node is None:node=ET.SubElement(gui,'GUIConfig',name='DarkMode')
        node.set('enable','yes' if dark else 'no')
        config.write(profile/'config.xml',encoding='utf-8',xml_declaration=True)
        if partial or override is not None:
            settings={'tab_width':4}
            if override is not None:settings['tray_mode']=override
            (profile/'editor-settings.json').write_text(json.dumps(settings))
        env=os.environ.copy();env.update(NOTEX_SHELL_MODE=mode,NOTEX_SHELL_LOG=str(log),NOTEX_SHELL_TRAY=str(tray if override is None else ['none','minimize','close','minimize_and_close'].index(override)),NOTEX_SHELL_REFERENCE='1' if host=='original' else '0')
        exe=a.notex.resolve() if host=='notex' else reference/'notepad++.exe'
        args=[str(exe)]
        if host=='notex':args+=['--multi-instance','--no-session','--profile',str(profile),'--plugin',str(base/'ShellProbe.dll')]
        else:args+=['-multiInst','-nosession','-noUpdater',f'-settingsDir={profile}']
        p=subprocess.Popen(args+[str(source)],cwd=folder,env=env)
        try:
            p.wait(timeout=35);output=log.read_text() if log.exists() else ''
            assert p.returncode==0 and 'PASS complete' in output,(label,p.returncode,output)
            assert source.read_bytes()==b'seed\n','Test altered source file'
        finally:
            if p.poll() is None:p.kill();p.wait()
        values=dict(line.removeprefix('RESULT ').split('=',1) for line in output.splitlines() if line.startswith('RESULT '))
        results.append({'case':label,'log':output,'values':values,'source_unchanged':True})
        print('PASS:',label,flush=True);return values
    if a.mode in ['all','windows']:
        assert run('original','windows')==run('notex','windows')
    if a.mode in ['all','tray']:
        # Installed 8.4.6 uses the yes/no minimize preference. The current
        # vendored source also defines close and minimize+close (2/3).
        for mode in range(2):assert run('original','tray',mode)==run('notex','tray',mode)
        for mode in [2,3]:run('notex','tray',mode)
        for mode in [1,2,3]:run('notex','tray',mode,partial=True)
        run('notex','tray',3,partial=True,override='none')
    if a.mode in ['all','clipboard']:
        assert run('original','clipboard')==run('notex','clipboard'),'Native clipboard outputs differ'
    if a.mode in ['all','theme']:
        for dark in [False,True]:assert run('original','theme',dark=dark)==run('notex','theme',dark=dark)
    version=tomllib.loads((Path(__file__).resolve().parents[1]/'Cargo.toml').read_text())['package']['version']
    report={'version':version,'architecture':'Windows x64 MSVC','executable_sha256':hashlib.sha256(a.notex.read_bytes()).hexdigest(),'passed':len(results),'mode':a.mode,'root':str(root),'results':results}
    (base/(a.mode+'-acceptance.json')).write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8')
    print('PASS:',len(results),'live cases',flush=True)

if __name__=='__main__':main()
