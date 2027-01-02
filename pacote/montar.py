"""Monta o que as pessoas baixam: python pacote/montar.py <programa.exe> <pasta de saida>

O numero da versao vem do Cargo.toml e as notas vem de crates/core/src/notas.md. Os dois tem de combinar.
"""
import re, shutil, subprocess, sys, zipfile
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
AQUI = RAIZ / "pacote"
FIM = """

### Como instalar

- Baixe o Charmillion.zip, extraia tudo e abra "Instalar Charmillion". Precisa de Windows 11 de 64 bits.
- É uma versão de teste. Baseado no [Smooth](https://github.com/fursonek/smooth), de fursonek e colaboradores, licença GPL-3.0.
"""


def versao():
    return re.search(r'^version = "(\d+\.\d+\.\d+(?:\+\d+)?)"$', (RAIZ / "Cargo.toml").read_text("utf-8"), re.M)[1].replace("+", ".")


def publicadas():
    """As versoes que ja sairam: cada uma deixa uma etiqueta no repositorio."""
    r = subprocess.run(["git", "tag", "--list", "v*"], cwd=RAIZ, capture_output=True, text=True)
    return {t[1:] for t in r.stdout.split()}


def da_vez(todas, saidas):
    """As notas desta versao e as das que vieram depois da ultima publicada, para quem baixa saber de tudo."""
    outras = []
    for t in todas[1:]:
        if t[0] in saidas:
            break
        outras.append(t)
    else:
        # Sem as etiquetas nao da para saber: so as da mesma familia (1.6.1 e 1.6.0).
        familia = lambda v: v.split(".")[:2]
        outras = [t for t in todas[1:] if familia(t[0]) == familia(todas[0][0])]
    return todas[0][2] + "".join(f"\n\n## Desde a {t[0]}\n\n{t[2]}" for t in outras)


def notas():
    """[(versao, data, texto)], a mais nova primeiro."""
    partes = (RAIZ / "crates/core/src/notas.md").read_text("utf-8").split("\n## ")[1:]
    out = []
    for p in partes:
        cab, corpo = p.split("\n", 1)
        v, data = (x.strip() for x in cab.split("|"))
        out.append((v, data, corpo.strip()))
    return out


def janela(texto):
    """Como o Bloco de Notas gosta."""
    return ("\ufeff" + texto.lstrip("\ufeff").replace("\r\n", "\n").replace("\n", "\r\n")).encode("utf-8")


def main(exe, saida):
    v, todas = versao(), notas()
    if todas[0][0] != v:
        sys.exit(f"Cargo.toml diz {v}, mas a primeira nota e da {todas[0][0]}")
    saida.mkdir(parents=True, exist_ok=True)
    (saida / "notas.md").write_text(da_vez(todas, publicadas()) + FIM, "utf-8", newline="\n")
    shutil.copy(exe, saida / "charmillion.exe")
    texto = "\n\n".join(f"CHARMILLION {v}  -  {d}\n{'=' * 46}\n\n" + re.sub(r"^### (.*)$", lambda m: m[1].upper(), t, flags=re.M) for v, d, t in todas)
    fonte = subprocess.run(["git", "archive", "--format=zip", "HEAD"], cwd=RAIZ, check=True, capture_output=True).stdout
    with zipfile.ZipFile(saida / "Charmillion.zip", "w", zipfile.ZIP_DEFLATED) as z:
        z.write(exe, "Instalar Charmillion.exe")
        for f in sorted(AQUI.glob("*.bat")):
            z.writestr(f.name, f.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n"))
        z.writestr("LEIA-ME.txt", janela((AQUI / "LEIA-ME.txt").read_text("utf-8").replace("{versao}", v)))
        z.writestr("NOTAS DAS VERSOES.txt", janela(texto + "\n"))
        z.write(RAIZ / "LICENSE", "LICENSE")
        z.writestr("codigo-fonte.zip", fonte)
        for f in sorted((AQUI / "Papel de parede").iterdir()):
            z.write(f, f"Papel de parede/{f.name}")
    print(v)


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
