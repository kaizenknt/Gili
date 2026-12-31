"""Prepara os arquivos de uma versão publicada: gili-app.zip (o nosso), gili-base.zip (o .NET, que quase nunca muda),
Gili-instalar.zip (tudo, para o primeiro uso) e versao.json, que a ilha lê para saber o que baixar.
Uso: python empacotar.py <pasta publicada> <pasta de saída> <número da versão>"""
import hashlib, json, sys, zipfile
from pathlib import Path

pasta, saida, versao = Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])
raiz = Path(__file__).resolve().parent.parent
saida.mkdir(parents=True, exist_ok=True)

arquivos = sorted((a for a in pasta.rglob("*") if a.is_file() and a.suffix != ".pdb" and a.name != "versao.json"),
                  key=lambda a: a.relative_to(pasta).as_posix())
nome = lambda a: a.relative_to(pasta).as_posix()
nosso = lambda a: a.name.startswith("Ilha") or a.name == "compilado.txt"
for precisa in ("Ilha.exe", "Ilha.dll", "IlhaNativa.exe"):
    if not (pasta / precisa).exists():
        sys.exit(f"Falta o {precisa} em {pasta}")

def hash_de(caminho):
    with open(caminho, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def pacote(zip_, lista):
    destino, conteudo = saida / zip_, hashlib.sha256()
    with zipfile.ZipFile(destino, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for a in lista:
            z.write(a, nome(a))
            conteudo.update(f"{nome(a)}\0{hash_de(a)}\n".encode())
    return {"arquivo": zip_, "tamanho": destino.stat().st_size, "sha256": hash_de(destino), "conteudo": conteudo.hexdigest()}

def novidades():
    """A primeira lista do NOVIDADES.md."""
    lista = []
    for linha in (raiz / "NOVIDADES.md").read_text(encoding="utf-8").splitlines():
        if linha.startswith("- "):
            lista.append(linha[2:].strip())
        elif lista and linha.startswith("#"):
            break
    return lista

info = {
    "versao": versao,
    "novidades": novidades(),
    "partes": [pacote("gili-app.zip", [a for a in arquivos if nosso(a)]),
               pacote("gili-base.zip", [a for a in arquivos if not nosso(a)])],
    "arquivos": [nome(a).replace("/", "\\") for a in arquivos],
}
texto = json.dumps(info, ensure_ascii=False, indent=1)
(saida / "versao.json").write_text(texto, encoding="utf-8")
(saida / "notas.md").write_text("\n".join(f"- {n}" for n in info["novidades"]) + "\n\nPara instalar pela primeira vez, baixe o **Gili-instalar.zip**. "
                                "Quem já usa recebe sozinho.\n", encoding="utf-8")

with zipfile.ZipFile(saida / "Gili-instalar.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for a in arquivos:
        z.write(a, "publicar/" + nome(a))
    z.writestr("publicar/versao.json", texto)
    for extra in ("3-instalar.bat", "4-desinstalar.bat", "scripts/instalar.ps1", "scripts/desinstalar.ps1"):
        z.write(raiz / extra, extra)
print(f"versão {versao}: {len(arquivos)} arquivos")
