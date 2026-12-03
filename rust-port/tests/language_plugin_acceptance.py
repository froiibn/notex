"""Run real C API DLLs and embedded-language comparisons on Windows x64."""
import argparse, hashlib, json, os, shutil, subprocess, uuid, tomllib
from pathlib import Path

SAMPLES={
 'cpp':('cpp',b'#define ENABLE 1\n#if ENABLE\nint main() { return 0; }\n#else\nint inactive;\n#endif\n'),
 'html':('html',b'<html><style>body { color: red; }</style>\n<script>const x = "text"; if (x) foo();</script>\n<?php echo $value; ?>\n</html>\n'),
 'html-embedded':('html',b'<div>\n<script language="vbscript">\nrem comment\ndim x\n</script>\n<script language="python">\nif True:\n print("yes")\n</script>\n</div>\n'),
 'html-django':('html',b'<div>{% if user %}{{ user.name }}{% endif %}</div>\n<script>var x=1;</script>\n'),
 'html-mako':('html',b'<%def name="hello(name)">\n${name}\n</%def>\n% if True:\n<p>yes</p>\n% endif\n'),
 'xml-disabled':('xml',b'<?xml version="1.0"?>\n<root><script>const x = 1;</script><![CDATA[<literal>]]></root>\n'),
 'xml-enabled':('xml',b'<?xml version="1.0"?>\n<root><script>const x = 1;</script><![CDATA[<literal>]]></root>\n'),
 'php':('php',b'<html>\n<?php\n$x = <<<TEXT\n$value\nTEXT;\necho "$x";\n?>\n</html>\n'),
 'python':('py',b'def hello(value):\n    message = f"hello {value!r}"\n    return message\n'),
 'javascript':('js',b'function hello(value) {\n const s = `hello ${value}`;\n return /ab+/gi.test(s);\n}\n'),
 'typescript':('ts',b'interface User { name: string; }\nconst hello = (u: User): string => `Hi ${u.name}`;\n'),
 'json':('json',b'{"name":"hello", "items":[true, false, null, 1.2e3], "escaped":"\\u1234"}\n'),
 'sql':('sql',b'SELECT name, count(*) FROM users WHERE enabled = 1;\n-- comment\n'),
 'scss':('scss',b'$color: red;\n.parent { color: $color;\n &:hover { color: blue; }\n}\n'),
}

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--root',type=Path,required=True);ap.add_argument('--notex',type=Path,required=True)
    ap.add_argument('--reference-root',type=Path,required=True);ap.add_argument('--mode',choices=['all','plugins','language','api','errors'],default='all')
    a=ap.parse_args();base=a.root.resolve();root=base/('run-'+uuid.uuid4().hex);root.mkdir(parents=True);exe=a.notex.resolve();results=[]
    reference=root/'reference';(reference/'plugins/CompatProbe').mkdir(parents=True)
    for name in ['notepad++.exe','langs.model.xml','stylers.model.xml','doLocalConf.xml']:shutil.copyfile(a.reference_root/'reference'/name,reference/name)
    shutil.copyfile(base/'CompatProbe.dll',reference/'plugins/CompatProbe/CompatProbe.dll')
    def run(label,mode,data=b'seed',suffix='txt',host='notex',plugins=(),case=None,extra_env=None):
        folder=root/label;profile=folder/'profile';profile.mkdir(parents=True)
        if any(Path(plugin).name=='NativeExternal.dll' for plugin in plugins):
            from native_external_lexer_smoke import FIXTURE_XML
            config=profile/'plugins/Config';config.mkdir(parents=True)
            (config/'NativeExternal.xml').write_text(FIXTURE_XML,encoding='utf-8')
        source=folder/('한글 🦀 & source.'+suffix);source.write_bytes(data);log=folder/'probe.log'
        env=os.environ.copy();env.update(NOTEX_COMPAT_MODE=mode,NOTEX_COMPAT_LOG=str(log),NOTEX_LANGUAGE_CASE=case or '',NOTEX_COMPAT_DEST=str(folder/'export.html'))
        if extra_env:env.update(extra_env)
        if host=='notex':
            args=[str(exe),'--multi-instance','--no-session','--profile',str(profile)]
            if mode=='load-failure':args+=['--plugin',str(base/'CompatProbe.dll')]
            for plugin in plugins:args+=['--plugin',str(plugin)]
            args+=['--plugin',str(base/'CompatProbe.dll'),str(source)]
        else:
            env['NOTEX_COMPAT_REFERENCE']='1'
            args=[str(reference/'notepad++.exe'),'-multiInst','-nosession','-noUpdater',f'-settingsDir={profile}',str(source)]
        p=subprocess.Popen(args,cwd=folder,env=env)
        try:
            p.wait(timeout=25);output=log.read_text() if log.exists() else ''
            assert p.returncode==0 and 'PASS complete' in output,(label,p.returncode,output)
            assert source.read_bytes()==data,'Plugin test modified the original file on disk'
        finally:
            if p.poll() is None:p.kill();p.wait()
        result={'case':label,'log':output,'source_unchanged':True};results.append(result);print('PASS:',label,flush=True)
        return {line.split('=',1)[0]:line.split('=',1)[1] for line in output.splitlines() if '=' in line},folder
    if a.mode in ['all','errors']:
        for stage in ['unicode','name','info','functions','ansi','name-null','functions-null','functions-negative']:
            run('callback-'+stage,'load-failure',plugins=[base/'Throwing.dll'],extra_env={'NOTEX_CALLBACK_STAGE':stage})
        for stage in ['count-throw','count-negative','name-throw']:
            run('external-'+stage,'load-failure',plugins=[base/'NativeExternal.dll'],extra_env={'NOTEX_EXTERNAL_FAULT':stage})
        for stage in ['factory-null','factory-throw']:
            run('external-'+stage,'factory-failure',plugins=[base/'NativeExternal.dll'],extra_env={'NOTEX_EXTERNAL_FAULT':stage})
    if a.mode in ['all','api']:
        run('api','api');run('callback-failures','callback-failures',plugins=[base/'Throwing.dll'])
        reference_notices,_=run('original-notices','notices',host='original')
        port_notices,_=run('notex-notices','notices')
        assert reference_notices==port_notices,'Notification payload and recursive mutation policy differ'
    if a.mode in ['all','plugins']:
        for folder,dll,mode in [('mimeTools','mimeTools.dll','mime'),('NppConverter','NppConverter.dll','converter'),('NppExport','NppExport.dll','export')]:
            plugin=root/folder;plugin.mkdir();source=Path('C:/Program Files/Notepad++/plugins')/folder/dll;copied=plugin/dll;shutil.copyfile(source,copied)
            result,work=run(mode,mode,b'# example\nprint("hello & safe")\n','py',plugins=[copied])
            results[-1]['dll_sha256']=hashlib.sha256(copied.read_bytes()).hexdigest()
            if mode=='export':
                html=(work/'export.html').read_text(encoding='utf-8',errors='replace');assert '<html' in html.lower() and '&amp;' in html and 'hello' in html
    if a.mode in ['all','language']:
        for name,(suffix,data) in SAMPLES.items():
            expected,_=run('original-'+name,'language',data,suffix,'original',case=name)
            actual,_=run('notex-'+name,'language',data,suffix,case=name,plugins=[base/'NativeReference.dll'])
            stages=[key for key in expected if key.endswith(('.styles','.folds','.states'))]
            differences=[key for key in stages if actual.get(key)!=expected[key]]
            assert all(actual.get('reference-'+key)==actual.get(key) for key in stages),(name,'current native reference differs')
            results[-1]['current_native_equal']=True
            # Current vendored XML explicitly colors CDATA delimiters as SGML
            # (21/22), while 8.4.6 colors the entire region as CDATA (17).
            if differences and name.startswith('xml'):
                assert all(key.endswith('.styles') for key in differences),(name,differences)
                for key in differences:
                    old,new=bytes.fromhex(expected[key]),bytes.fromhex(actual[key])
                    assert all(a==b or (a==17 and b in (21,22)) for a,b in zip(old,new)),(name,key)
                results[-1]['reference_version_difference']='CDATA delimiters: legacy 17, current native 21/22; current reference matched'
            elif differences:
                results[-1]['reference_version_difference']={'legacy_host':'8.4.6','different_fields':differences,'current_vendored_native_equal':True}
            assert actual['open.styles']==actual['undo.styles'],name+' undo styles'
            results[-1]['legacy_host_equal']=not differences
            if name in ['html','xml-enabled','xml-disabled']:
                position=data.index(b'const');style=bytes.fromhex(actual['open.styles'])[position]
                assert (style>=40)==(name!='xml-disabled'),(name,style)
    version=tomllib.loads((Path(__file__).resolve().parents[1]/'Cargo.toml').read_text())['package']['version']
    report={'version':version,'architecture':'Windows x64 MSVC','notex_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'mode':a.mode,'passed':len(results),'root':str(root),'results':results}
    (base/(a.mode+'-acceptance.json')).write_text(json.dumps(report,ensure_ascii=False,indent=2),encoding='utf-8');print('PASS:',len(results),'live cases',flush=True)
if __name__=='__main__':main()
