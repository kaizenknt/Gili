#!/usr/bin/env python3
"""Passa os modelos do Real-ESRGAN (.pth) para o formato que o Gili lê (nucleo::neural). Só é preciso para refazer os
arquivos de IlhaRust/nucleo/redes; o Gili não usa Python.

    python3 scripts/rede.py realesr-animevideov3.pth realesr-general-wdn-x4v3.pth

Os dois estão em https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0 (BSD de 3 cláusulas).
"""
import collections, io, pathlib, pickle, struct, sys, zipfile
import numpy as np

AQUI = pathlib.Path(__file__).resolve().parent.parent / "IlhaRust/nucleo/redes"


class SoNumeros(pickle.Unpickler):
    """Um .pth pode trazer código: aqui só entram números, e qualquer outra coisa é recusada."""

    def __init__(self, dados, zipado, raiz):
        super().__init__(dados)
        self.zipado, self.raiz = zipado, raiz

    def find_class(self, modulo, nome):
        if (modulo, nome) == ("collections", "OrderedDict"):
            return collections.OrderedDict
        if (modulo, nome) == ("torch._utils", "_rebuild_tensor_v2"):
            return lambda d, de, tamanho, passo, *_: np.array(
                np.lib.stride_tricks.as_strided(d[de:], tamanho, [p * d.itemsize for p in passo]), "f4")
        if modulo == "torch" and nome in ("FloatStorage", "HalfStorage"):
            return np.float32 if nome == "FloatStorage" else np.float16
        raise pickle.UnpicklingError(f"recusado: {modulo}.{nome}")

    def persistent_load(self, p):
        return np.frombuffer(self.zipado.read(f"{self.raiz}/data/{p[2]}"), p[1])


def ler(arquivo):
    z = zipfile.ZipFile(arquivo)
    nome = next(n for n in z.namelist() if n.endswith("data.pkl"))
    d = SoNumeros(io.BytesIO(z.read(nome)), z, nome.split("/")[0]).load()
    return d.get("params_ema", d.get("params", d))


def gravar(d, destino):
    camadas = [k for k in d if k.endswith("weight") and d[k].ndim == 4]
    s = b"GILI" + struct.pack("<BB", 1, len(camadas))
    for k in camadas:
        n = int(k.split(".")[1])
        pesos, dobra = d[k], d.get(f"body.{n + 1}.weight")
        sai, entra = pesos.shape[:2]
        # Um byte por peso, com uma escala para cada saída: um quarto do tamanho, sem diferença que se veja
        escala = np.abs(pesos).reshape(sai, -1).max(1) / 127
        s += struct.pack("<BBB", entra, sai, dobra is not None) + escala.astype("<f4").tobytes()
        s += np.clip(np.round(pesos / escala[:, None, None, None]), -127, 127).astype("i1").tobytes()
        s += d[f"body.{n}.bias"].astype("<f4").tobytes()
        if dobra is not None:
            s += dobra.astype("<f4").tobytes()
    destino.write_bytes(s)
    print(destino.name, len(s), "bytes")


if __name__ == "__main__":
    gravar(ler(sys.argv[1]), AQUI / "desenho.rede")
    # O "wdn" é o que tira menos ruído: o outro deixa a pele e o tecido lisos demais
    gravar(ler(sys.argv[2]), AQUI / "foto.rede")
