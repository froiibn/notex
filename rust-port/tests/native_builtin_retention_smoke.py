"""Exercise no-session built-in retention with private saved visibility only."""
import argparse
import ctypes
from ctypes import wintypes
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess

from native_builtin_workspace_smoke import (Remote, ALL, TCM_GETITEMCOUNT,
    WM_MBUTTONUP, row_point, packed, tabs, finish, wait_for, physical_coordinates)
from native_app_smoke import post, send, user32, windows


GROUPS = [['workspace', 'documents', 'project_1', 'project_2', 'project_3'],
          ['functions', 'document_map', 'clipboard', 'characters'], ['markdown']]
TITLES = dict(zip(ALL, ['Workspace', 'Document List', 'Function List', 'Markdown Preview',
                       'Document Map', 'Clipboard History', 'Character Panel',
                       'Project 1', 'Project 2', 'Project 3']))
CATEGORY = dict(clipboard=0, documents=1, characters=2, workspace=3,
                project_1=4, project_2=4, project_3=4, document_map=5, functions=6)


@physical_coordinates()
def verify(executable, workspace=None):
    with TemporaryDirectory(prefix='notex-builtin-retention-', dir=workspace) as temporary:
        root = Path(temporary)
        document = root / 'document.md'
        document.write_bytes(b'# Retention\r\n')
        original_cursor = wintypes.POINT()
        assert user32.GetCursorPos(ctypes.byref(original_cursor))
        try:
            for index, keep in enumerate([[False] * 8, [True] * 8,
                                          [False, True, False, False, False, False, True, False]]):
                profile = root / f'profile-{index}'
                profile.mkdir()
                saved = dict(version=1, groups=GROUPS, selected=['documents', 'clipboard', 'markdown'], open=ALL)
                sidecar = profile / 'builtin-panel-groups.json'
                sidecar.write_text(json.dumps(saved), encoding='utf-8')
                (profile / 'preferences-extra.json').write_text(json.dumps(dict(keep_panels_without_session=keep)), encoding='utf-8')
                process = subprocess.Popen([str(executable), '--multi-instance', '--no-session',
                                            '--profile', str(profile), '--', str(document)], cwd=root)
                remote = None
                main = None
                try:
                    main = wait_for(process, 'no-session main window', lambda: windows(process, class_name='notex'))[0]
                    remote = Remote(process)
                    groups = wait_for(process, 'built-in tab controls', lambda:
                                      (controls := [user32.GetDlgItem(main, 32305 + number) for number in range(3)]) and
                                      all(controls) and controls)
                    expected = [[TITLES[panel] for panel in group if panel in CATEGORY and keep[CATEGORY[panel]]]
                                for group in GROUPS]
                    wait_for(process, 'retained categories and closed Markdown', lambda:
                             [tabs(remote, control) for control in groups] == expected)
                    assert json.loads(sidecar.read_text(encoding='utf-8')) == saved
                    if keep[1]:
                        item = tabs(remote, groups[0]).index('Document List')
                        point = row_point(remote.rectangle(groups[0], item, True))
                        post(groups[0], WM_MBUTTONUP, 0, packed(point.x, point.y))
                        wait_for(process, 'runtime retained panel closed', lambda:
                                 'Document List' not in tabs(remote, groups[0]))
                        current = json.loads(sidecar.read_text(encoding='utf-8'))
                        assert current['open'] == saved['open']
                        assert current['selected'] == saved['selected']
                finally:
                    if remote is not None:
                        finish(process, main, remote)
                    elif process.poll() is None:
                        process.kill()
                        process.wait(timeout=5)
                current = json.loads(sidecar.read_text(encoding='utf-8'))
                assert current['open'] == saved['open'] and current['selected'] == saved['selected']
        finally:
            user32.SetCursorPos(original_cursor.x, original_cursor.y)
        print('PASS no-session empty/all/subset retention, all seven built-in categories, Markdown closed, runtime close preserves saved visibility and selection')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('executable', type=Path)
    parser.add_argument('--workspace', type=Path)
    args = parser.parse_args()
    verify(args.executable.resolve(strict=True), args.workspace)
