"""Resto do barramento de eventos da base antiga (SPEC §3, ADR-0007).

Recomeço (2026-12-09, docs/recomeco.md): o barramento foi removido com a base antiga; sobra só o
`envelope`, de onde o motor de memória tira o `uuid7`.
"""

from jarvis.barramento.envelope import (
    Envelope,
    Fonte,
    Prioridade,
    Tipo,
    Trust,
    uuid7,
)

__all__ = [
    "Envelope",
    "Fonte",
    "Prioridade",
    "Tipo",
    "Trust",
    "uuid7",
]
