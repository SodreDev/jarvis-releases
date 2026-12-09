"""Pasta curta para os sockets Unix dos testes da ponte.

O caminho de um socket Unix tem teto de ~108 bytes (`sun_path`). O `tmp_path` do pytest mora sob o
`--basetemp`, dentro do `$TMPDIR`, e esse caminho pode ser longo (o `$TMPDIR` por card do
Orchestrator tem 60+ caracteres): o `bind` falha com «AF_UNIX path too long». Os sockets vão,
então, numa pasta curta criada à parte e apagada no fim do teste.
"""

from __future__ import annotations

import os
import shutil
import tempfile
from collections.abc import Iterator
from pathlib import Path

import pytest

_TETO_DA_PASTA = 40
"""Caracteres no máximo da pasta curta, para sobrar espaço a `jarvis/navegador/<nome>`."""


def _base_curta() -> Path:
    for candidata in (f"/run/user/{os.getuid()}", "/tmp"):  # noqa: S108 — só a pasta-mãe de um mkdtemp
        if os.access(candidata, os.W_OK | os.X_OK):
            return Path(candidata)
    raise RuntimeError("sem /run/user/<uid> nem /tmp graváveis para os sockets dos testes")


@pytest.fixture
def pasta_curta() -> Iterator[Path]:
    """Pasta 0700 de caminho curto, só deste teste; some ao fim dele."""
    pasta = Path(tempfile.mkdtemp(prefix="jv", dir=_base_curta()))
    assert len(str(pasta)) <= _TETO_DA_PASTA, pasta
    try:
        yield pasta
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
