"""Mede o Dome em uma biblioteca temporária com uma instância, sem abrir o jogo."""

import argparse
import json
import os
from pathlib import Path
from statistics import mean
import subprocess
import tempfile
import time


def medir(pid):
    campos = {}
    for linha in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
        nome, _, valor = linha.partition(":")
        if nome in {"Rss", "Pss", "Anonymous", "Swap", "Private_Clean", "Private_Dirty"}:
            campos[nome] = int(valor.split()[0]) * 1024
    return {
        "residente": campos["Rss"],
        "proporcional": campos["Pss"],
        "residente_privada": campos["Private_Clean"] + campos["Private_Dirty"],
        "anonima": campos["Anonymous"],
        "swap": campos["Swap"],
    }


def executar(executavel, raiz, quantidade):
    pasta = raiz / "dome" / "instances" / "teste"
    pasta.mkdir(parents=True)
    dados = {
        "id": "teste",
        "name": "Teste",
        "version": "1.21.1",
        "mcType": "vanilla",
        "path": str(pasta),
        "created": "2026-09-19T00:00:00Z",
    }
    (pasta / "instance.json").write_text(json.dumps(dados))
    ambiente = dict(os.environ, XDG_DATA_HOME=str(raiz))
    processo = subprocess.Popen([executavel], env=ambiente)
    try:
        time.sleep(30)
        amostras = []
        for i in range(quantidade):
            if i:
                time.sleep(1)
            if processo.poll() is not None:
                raise RuntimeError("O Dome encerrou antes do fim da medição.")
            amostras.append(medir(processo.pid))
        cache = (raiz / "dome/cache/minecraft-news-v3.json").exists()
        pico = max(a["residente"] for a in amostras)
        valido = cache and all(a["swap"] == 0 for a in amostras)
        return {
            "executavel": str(executavel),
            "amostras": len(amostras),
            "cache_noticias": cache,
            "abaixo_de_50_MB_RSS": pico < 50_000_000 if valido else None,
            "media_MB": {
                nome: round(mean(a[nome] for a in amostras) / 1_000_000, 2)
                for nome in amostras[0]
            },
            "pico_residente_MB": pico / 1_000_000,
            "pico_privado_MB": max(a["residente_privada"] for a in amostras) / 1_000_000,
        }
    finally:
        if processo.poll() is None:
            processo.terminate()
            try:
                processo.wait(timeout=5)
            except subprocess.TimeoutExpired:
                processo.kill()
                processo.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executavel", type=Path, nargs="?",
                        default=Path(__file__).resolve().parents[1] / "target/release/dome-launcher")
    parser.add_argument("--amostras", type=int, default=30)
    args = parser.parse_args()
    if args.amostras < 1:
        parser.error("--amostras deve ser positivo")
    with tempfile.TemporaryDirectory() as pasta:
        print(json.dumps(executar(args.executavel.resolve(), Path(pasta), args.amostras), indent=2))
