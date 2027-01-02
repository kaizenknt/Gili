# Gili

Ilha dinâmica, dock, barras de tarefas e estilos para o Windows 11. Tudo nativo: a parte que fica na tela é em Rust, desenhada pelo compositor do Windows, e a Central de Personalização é em C#.

- **Ilha:** música com letra, mensagens, códigos de login, timer, chamadas, volume, downloads e conversor de arquivos.
- **PC travado:** Ctrl+Alt+Esc mostra o que parou de responder e fecha na hora.
- **Tela da música:** capa grande, fundo com as cores dela e a letra inteira acendendo.
- **Papel de parede:** solte uma imagem na ilha; se for pequena, a Imagem nítida aumenta sem borrar, com uma IA leve que roda no próprio PC.
- **Ver sem abrir:** Espaço no Explorador mostra fotos, PDF, textos e zip.
- **Arquivos soltos na ilha:** guardar, converter, mandar para o celular por QR code, ou descobrir qual programa está usando.
- **Estilos:** Ilhas, Mac, Windows 7, XP, 8 e 10, Retrô, Terminal, Console, ChromeOS, Ubuntu, Minimal, Produtividade e outros. Cada um muda a barra, as janelas e as animações.
- **Dock:** widgets que se empilham ou ficam soltos na tela, pastas, miniaturas ao vivo e progresso no ícone.
- **Central:** cores, papel de parede, dock, janelas, desempenho e recursos do Windows em um lugar só.

## Instalar

1. Baixe o **Gili-instalar.zip** na [versão mais nova](../../releases/latest) e extraia em uma pasta que não vá apagar.
2. Abra `publicar\IlhaNativa.exe`, ou rode o `3-instalar.bat` para colocar no Windows para todos os usuários.

Os programas não têm assinatura digital, então o Windows pode avisar que não conhece o autor.

## Atualizações

O Gili procura uma versão nova de hora em hora e se atualiza quando você não está em tela cheia. Para desligar ou procurar na hora: Central, Windows, Atualizações. Instalado pelo `3-instalar.bat` (em `C:\Windows\Ilha`), ele pede a permissão de administrador, então avisa e espera o seu clique.

Cada mudança enviada para `main` é compilada e publicada pelo GitHub Actions (`.github/workflows/publicar.yml`).

## Compilar no PC

Rode `0-preparar-rust.bat` uma vez e depois `2-compilar.bat`. É preciso o SDK do .NET 10. Os detalhes de cada parte estão no [DOCUMENTACAO.md](DOCUMENTACAO.md).

## Código de outros projetos

- `IlhaRust/crates` (motion, shapes, compose): do [Smooth](https://github.com/fursonek/smooth), licenças MIT e Apache 2.0, incluídas em cada pasta.
- `Ilha/Terceiros/libmsstyle`: do [msstyleEditor](https://github.com/nptr/msstyleEditor), licença MIT, incluída na pasta.
- `IlhaRust/nucleo/redes`: pesos do [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN), licença BSD de 3 cláusulas, incluída na pasta e junto do programa (`IlhaLicencas.txt`).
- [NAudio](https://github.com/naudio/NAudio), licença MIT.

Ideias, sem código: [PixelR](https://github.com/Rover1218/PixelR), para o painel de quando o PC trava; [Limani](https://github.com/ckagias/limani) e [PixelPerch](https://github.com/Rover1218/PixelPerch), para ver arquivos com Espaço; [MacDock](https://github.com/wanghcongcong-lulu/MacDock), para as medidas na busca; [FluentFlyout](https://github.com/unchihugo/FluentFlyout), para o aviso de Caps Lock; [Noctali](https://noctali-bar.nctzpl.workers.dev), para a tela da música, o Gili no celular, a cor do vidro, os blocos grandes, os ícones de vidro e os widgets empilhados; [Pilune](https://junndung.github.io/pilune/), para os comandos no Iniciar, anotar prints, a galeria de quadros, o código do visual e o palco.

Os quadros da galeria são obras de domínio público (CC0) do [Cleveland Museum of Art](https://www.clevelandart.org/open-access), baixadas na hora.
