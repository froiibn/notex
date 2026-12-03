"""Check the workspace link preference in the real app using private junctions."""
import argparse
import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from native_builtin_workspace_smoke import (Remote, tree_items, select_tree, finish, wait_for,
    WM_KEYDOWN, TVM_GETNEXTITEM, TVGN_CHILD, TVGN_NEXT, physical_coordinates)
from native_app_smoke import editor_bytes, post, send, user32, windows


@physical_coordinates()
def verify(executable, workspace=None):
    with TemporaryDirectory(prefix='notex-workspace-links-', dir=workspace) as temporary:
        root = Path(temporary)
        physical = root / 'physical'
        child = physical / 'child'
        child.mkdir(parents=True)
        reference = child / 'reference.txt'
        content = b'Opened through an allowed workspace junction.\r\n'
        reference.write_bytes(content)
        document = root / 'host.txt'
        document.write_bytes(b'Host\r\n')
        alias, back = physical / 'alias', child / 'back'
        original_cursor = wintypes.POINT()
        assert user32.GetCursorPos(ctypes.byref(original_cursor))
        try:
            for link, target in [(alias, child), (back, physical)]:
                subprocess.run(['cmd', '/D', '/C', 'mklink', '/J', str(link), str(target)],
                               check=True, capture_output=True, creationflags=0x08000000)
            for enabled in [False, True]:
                profile = root / f'profile-{enabled}'
                profile.mkdir()
                (profile / 'preferences-extra.json').write_text(json.dumps(dict(workspace_symlinks=enabled)), encoding='utf-8')
                config = ET.Element('NotepadPlus')
                browser = ET.SubElement(config, 'FileBrowser')
                folder = ET.SubElement(browser, 'root', foldername=str(physical))
                for path in (physical, child, alias):
                    ET.SubElement(folder, 'expanded', path=str(path))
                ET.ElementTree(config).write(profile / 'config.xml', encoding='utf-8', xml_declaration=True)
                process = subprocess.Popen([str(executable), '--multi-instance', '--profile', str(profile),
                                            '--', str(document)], cwd=root)
                main, remote = None, None
                try:
                    main = wait_for(process, 'main window', lambda: windows(process, class_name='notex'))[0]
                    remote = Remote(process)
                    tree = wait_for(process, 'visible workspace', lambda: windows(process, parent=main,
                                    class_name='SysTreeView32', title='Folder as Workspace'))[0]
                    wait_for(process, 'workspace junction policy restored', lambda:
                             ('alias' if enabled else 'alias [link]') in tree_items(remote, tree))
                    entries = tree_items(remote, tree)
                    assert 'back [link]' in entries, 'Ancestor junction must remain non-expandable'
                    if enabled:
                        assert 'alias [link]' not in entries
                        assert 'reference.txt' in entries
                        item = send(tree, TVM_GETNEXTITEM, TVGN_CHILD, entries['alias'])
                        while item and remote.label(tree, item) != 'reference.txt':
                            item = send(tree, TVM_GETNEXTITEM, TVGN_NEXT, item)
                        assert item, 'Allowed alias must expose its actual file child'
                        select_tree(process, remote, tree, item)
                        post(tree, WM_KEYDOWN, 0x0D)
                        wait_for(process, 'allowed junction reference opened', lambda:
                                 any(editor_bytes(editor) == content for editor in windows(process, parent=main, class_name='Scintilla')))
                    else:
                        assert 'alias' not in entries
                finally:
                    if remote is not None:
                        finish(process, main, remote)
                    elif process.poll() is None:
                        process.kill()
                        process.wait(timeout=5)
            assert reference.read_bytes() == content
        finally:
            user32.SetCursorPos(original_cursor.x, original_cursor.y)
            # Remove the junction objects themselves before temporary-tree cleanup.
            for link in (back, alias):
                if os.path.lexists(link):
                    os.rmdir(link)
        print('PASS workspace link opt-in, disabled alias leaf, local linked reference, ancestor cycle rejected, referenced bytes unchanged')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('--workspace', type=Path)
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True), args.workspace)
