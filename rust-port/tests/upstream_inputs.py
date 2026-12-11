"""Read-only external inputs shared by native fixture builders."""
import json
import os
from pathlib import Path


def upstream_dir(repository=None):
    repository = Path(repository or Path(__file__).resolve().parents[2]).resolve()
    revision = json.loads((repository / 'scripts/upstream-source.json').read_text(encoding='utf-8-sig'))['Revision']
    override = os.environ.get('NOTEX_UPSTREAM_DIR')
    source = Path(override) if override else repository.parent / 'notex-upstream' / revision
    if not source.is_absolute() or '..' in source.parts:
        raise ValueError('NOTEX_UPSTREAM_DIR must be an absolute path without parent traversal')
    source = source.resolve()
    if source == repository or repository in source.parents:
        raise ValueError('External upstream sources must be outside the NoteX checkout')
    return source
