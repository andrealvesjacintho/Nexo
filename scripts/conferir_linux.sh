#!/usr/bin/env bash
# Somente o agente efêmero. Não acessa perfis, quadros ou áreas de transferência de usuários.
set -euo pipefail
cd "$(dirname "$0")/.."
test "$GITHUB_ACTIONS" = true
test "$RUNNER_ENVIRONMENT" = github-hosted
modo=${1:-deb}
id=io.github.andrealvesjacintho.Nexo
v=$(awk -F'"' '/^version = / {print $2;exit}' linux/Cargo.toml)
dest="$PWD/builds/conferencia"
mkdir -p "$dest"
if [[ -z ${NEXO_XVFB:-} ]]; then
  if [[ $modo = deb ]]; then
    pkg=builds/Nexo-$v-amd64.deb
    test "$(dpkg-deb -f "$pkg" Version)" = "$v"
    dpkg-deb -c "$pkg" | tee "$dest/conteudo-deb.txt"
    test "$(grep -c '^-' "$dest/conteudo-deb.txt")" = 4
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "./$pkg"
    cmp linux/target/release/nexo /usr/bin/nexo
    test "$(nexo --version)" = "Nexo $v"
    ldd /usr/bin/nexo | tee "$dest/dependencias.txt"
    ! grep -Eq 'not found|wine' "$dest/dependencias.txt" || exit 1
    export HOME
    HOME=$(mktemp -d)
    export XDG_DATA_HOME="$HOME/.local/share" XDG_CONFIG_HOME="$HOME/.config" XDG_RUNTIME_DIR="$HOME/run"
    mkdir -p -m700 "$XDG_RUNTIME_DIR"
  else
    pacote="builds/Nexo-$v-x86_64.flatpak"
    flatpak --user install --noninteractive -y "$pacote"
    local_app=$(flatpak --user info --show-location "$id")
    cmp "$local_app/files/bin/nexo" builds/flatpak.*/origem/usr/bin/nexo
    flatpak --user info --show-permissions "$id" | tee "$dest/permissoes.txt"
    if grep -Eq 'filesystems=.*(home;|host;)|shared=.*network' "$dest/permissoes.txt"; then exit 1; fi
  fi
  export NEXO_XVFB=1
  exec xvfb-run -a -s '-screen 0 1280x800x24' dbus-run-session -- bash scripts/conferir_linux.sh "$modo"
fi
export GDK_BACKEND=x11 GTK_A11Y=none GSK_RENDERER=cairo
openbox --sm-disable > /dev/null 2>&1 &
if [[ $modo = deb ]]; then
   app=(/usr/bin/nexo)
   dados="$XDG_DATA_HOME/nexo/quadros"
else
   app=(flatpak --user run --env=GDK_BACKEND=x11 --env=GSK_RENDERER=cairo --env=GTK_A11Y=none "$id")
   dados="$HOME/.var/app/$id/data/nexo/quadros"
fi
cd "$HOME"
log="$dest/aplicativo-$modo.txt"
capturar(){ import -window root "$dest/$1-$modo.png"; }
falhou(){ local rc=$?; trap - EXIT; if [[ $rc != 0 ]]; then capturar falha || true; tail -30 "$log" || true; echo "Falhou na verificação $passo"; fi; exit "$rc"; }
passo=inicio
trap falhou EXIT
esperar(){
  for i in $(seq 1 100); do
    # WM_NAME perde o travessão e os acentos em algumas combinações de GTK e X11.
    local titulo
    titulo=$(xdotool getactivewindow getwindowname 2>/dev/null || true)
    if [[ $titulo =~ $1 ]]; then sleep 0.45; return 0; fi
    kill -0 "$pid" || return 1
    sleep 0.15
  done
  echo "Janela não encontrada ($1)"; xdotool getactivewindow getwindowname || true; return 1
}
tecla(){ xdotool key --clearmodifiers "$@"; sleep 0.20; }
clique(){ xdotool mousemove "$1" "$2"; xdotool click 1; sleep 0.18; }
arrastar(){
  xdotool mousemove "$1" "$2" mousedown 1
  for i in 1 2 3 4 5 6; do xdotool mousemove --sync "$(($1+($3-$1)*i/6))" "$(($2+($4-$2)*i/6))"; sleep 0.03; done
  xdotool mouseup 1; sleep 0.18
}
# Mede somente o processo do aplicativo. O Flatpak pode ter um PID intermediário.
registrar_consumo(){
  local p t nome
  for p in /proc/[0-9]*/comm; do
    nome=$(cat "$p" 2>/dev/null || true)
    if [[ $nome == nexo ]]; then
      t=${p%/comm}
      if [[ -r $t/status ]]; then
        printf '%s ' "$1"
        awk '/^VmHWM:|^VmRSS:/ {printf "%s %s kB ",$1,$2}' "$t/status"
        awk '{ print "CPU_tiques=" $14+$15 }' "$t/stat"
      fi
    fi
  done
}
abrir(){
  local inicio
  inicio=$(date +%s%3N)
  "${app[@]}" >> "$log" 2>&1 & pid=$!
  esperar '^Nexo$'
  echo "Abertura $modo até janela ativa, em ms sem a pausa de estabilização: $(($(date +%s%3N)-inicio-450))"
}
fechar(){ tecla alt+F4; for i in $(seq 1 50); do if ! kill -0 "$pid" 2>/dev/null;then wait "$pid";return;fi;sleep .15;done;echo 'Janela não fechou';return 1; }
passo=biblioteca
sleep 1
test ! -e "$dados/Quadro.nexo"
abrir
capturar inicio
# O botão de criação no tema escuro deve continuar quadrado, mesmo ao lado da marca.
tamanho=$(convert "$dest/inicio-$modo.png" -crop 58x70+1120+13 +repage -colorspace Gray -threshold 70% -trim -format '%wx%h' info:)
echo "Área clara do botão de criação: $tamanho"
test "$tamanho" = "44x44"
passo=ajuda
tecla F1; esperar '^Ajuda do Nexo'
sleep .5; capturar ajuda
sleep .6; capturar movimento
if cmp -s "$dest/ajuda-$modo.png" "$dest/movimento-$modo.png"; then echo "Demonstração estática";exit 1;fi
tecla Escape; esperar '^Nexo$'
passo=criacao
tecla ctrl+n; esperar '^Novo quadro'
tecla Return; esperar '^Quadro .*Nexo$'
# Só há um quadro em branco, sem cursores nem janelas de outras aplicações.
# Compara pixels da área da demonstração. As animações do botão ficam fora do recorte.
foto_dica(){ import -window root -crop 450x718+86+74 "$1"; }
diferenca(){
  local n rc=0
  n=$(compare -metric AE "$1" "$2" null: 2>&1) || rc=$?
  if [[ $rc -gt 1 || ! $n =~ ^[0-9]+$ ]]; then echo "Erro ao comparar: $n" >&2; return 1; fi
  echo "$n"
}
passo=dicas
xdotool mousemove 670 391
sleep .6
fotos=$(mktemp -d)
foto_dica "$fotos/vazio.png"
capturar barra
lateral=$(convert "$dest/barra-$modo.png" -crop 44x44+22+154 +repage -colorspace Gray -threshold 12% -trim -format '%wx%h' info:)
echo "Área selecionada da barra: $lateral"
test "$lateral" = "40x40"
registrar_consumo vazio
sleep 2
registrar_consumo repouso
for k in {0..11}; do
  y=$((176+k*42))
  xdotool mousemove 43 "$y"
  sleep .8
  foto_dica "$fotos/a.png"
  sleep .6
  foto_dica "$fotos/b.png"
  visivel=$(diferenca "$fotos/vazio.png" "$fotos/a.png")
  animando=$(diferenca "$fotos/a.png" "$fotos/b.png")
  echo "Toolbar $k, pixels exibidos $visivel, pixels em movimento $animando"
  if [[ $k = 11 ]]; then
    # O botão de configurações só tem dica curta e não deve iniciar um GIF.
    if (( visivel >= 10000 || animando >= 15 )); then capturar "dica-$k"; exit 1; fi
    continue
  fi
  if (( visivel < 10000 || animando < 15 )); then capturar "dica-$k";exit 1; fi
  if [[ $k = 3 ]]; then
    capturar dica
    # Amostra do cartão fora do GIF. A cor predominante deve ser a do painel do Nexo.
    convert "$dest/dica-$modo.png" -crop 255x68+102+347 +repage -format %c histogram:info:- > "$fotos/cores-escuro"
    grep -i '#101010' "$fotos/cores-escuro"
  fi
  if [[ $k = 9 ]]; then capturar atalho; fi
done
xdotool mousemove 670 391
sleep .5
foto_dica "$fotos/fim.png"
oculto=$(diferenca "$fotos/vazio.png" "$fotos/fim.png")
registrar_consumo sair_das_dicas
echo "Ao sair da barra, pixels diferentes $oculto"
test "$oculto" -lt 50
passo=nota
tecla n; clique 250 228; esperar '^Editar texto'
xdotool type --delay 45 'Nota do Nexo'; tecla Return
printf 'Olá, ação' | xclip -selection clipboard -in; tecla ctrl+v
tecla ctrl+a; tecla ctrl+b; tecla ctrl+shift+Left; sleep .3
capturar editar
tecla Escape; esperar '^Quadro .*Nexo$'
passo=texto
tecla t; clique 785 258; esperar '^Editar texto'
xdotool type --delay 36 'Conexoes'; tecla Escape
passo=conexao
tecla c; clique 305 270; clique 812 282
xdotool mousemove 838 220; sleep .15
# Um segundo pino da nota guarda sua própria corda e promove apenas este quadro.
tecla ctrl+s; sleep .6
passo=pinos_independentes
tecla p; clique 410 365; clique 290 390
# Dentro da mesma nota P continua ativo. Fora dela, clicar no fundo não cria pino solto.
xdotool mousemove 548 375; clique 630 375
# O destino fica no interior da nota, perto do segundo pino, sem tocar a cabeça dele.
tecla c; clique 812 282; clique 382 350
xdotool mousemove 555 446; sleep .2
# Apenas os dois pinos extras da mesma nota. O principal fica acima da área.
passo=cordas_por_area
tecla n; clique 535 468; esperar '^Editar texto'
xdotool type --delay 35 'Destino'; tecla Escape; esperar '^Quadro .*Nexo$'
tecla c; arrastar 178 330 520 410; clique 609 566
xdotool mousemove 928 455; tecla ctrl+z; tecla ctrl+y; tecla Escape
passo=desenho
tecla b; arrastar 245 540 475 620
tecla a; arrastar 558 476 756 535
passo=imagem
xdotool mousemove 987 580
convert -size 330x174 gradient:'#42659b-#ffc897' foto.png
xclip -selection clipboard -t image/png -in < foto.png
tecla ctrl+v; sleep 1
tecla ctrl+d; tecla ctrl+z; tecla ctrl+y; tecla ctrl+z; tecla Escape
passo=salvar
tecla ctrl+s; sleep .6
capturar quadro
tecla ctrl+w; esperar '^Nexo$'
sleep 0.6; capturar miniatura
db="$dados/Quadro.nexo"
test -s "$db"
test "$(sqlite3 "$db" 'PRAGMA integrity_check;')" = ok
consulta(){ sqlite3 "$db" "SELECT json_array_length(cast(json as text), '$.board.images'), json_array_length(cast(json as text), '$.board.cords'), (SELECT count(*) FROM media) FROM document WHERE id=1;"; }
antes=$(consulta)
echo "Estado sintético $antes"
test "$antes" = '6|4|1'
test "$(sqlite3 "$db" 'PRAGMA user_version')" = 15
test "$(sqlite3 "$db" "SELECT json_array_length(cast(json as text),'$.board.images[0].pinos_extras') FROM document WHERE id=1;")" = 2
# Uma das ligações deve chegar ao pino adicional, não à âncora principal.
test "$(sqlite3 "$db" "SELECT COUNT(*) FROM document, json_each(cast(document.json as text), '$.board.cords') AS c WHERE json_extract(c.value,'$.to')=json_extract(cast(document.json as text),'$.board.images[0].pinos_extras[0][0]')")" = 1
compgen -G "$dados/Quadro.v*.bak.nexo" >/dev/null
# As duas novas cordas devem partir exatamente dos extras e terminar na terceira peça.
python3 - "$db" <<'PY'
import json, sqlite3, sys
with sqlite3.connect(sys.argv[1]) as db:
    board = json.loads(db.execute("SELECT json FROM document WHERE id=1").fetchone()[0])["board"]
extras = {p[0] for p in board["images"][0]["pinos_extras"]}
destino = board["images"][2]["id"]
origens = [c["from"] for c in board["cords"] if c["to"] == destino]
assert len(origens) == 2 and set(origens) == extras, (origens, extras, destino)
PY
echo 'Pinos independentes, migração e duas origens por área OK.'
test "$(sqlite3 "$db" "SELECT instr(cast(json as text),'Olá, ação')>0 FROM document")" = 1
passo=reabrir
fechar
# Muda só a nota do cenário descartável criado neste Xvfb. A próxima abertura
# também verifica a margem da folha sobre o fundo real, sem selecionar o elemento.
python3 - "$db" <<'PY'
import json, sqlite3, sys
with sqlite3.connect(sys.argv[1]) as c:
    doc = json.loads(c.execute("SELECT json FROM document WHERE id=1").fetchone()[0])
    itens = doc["board"]["images"]
    assert len(itens) == 6 and len(itens[0]["pinos_extras"]) == 2
    nota = itens[0]["text"]
    assert nota["note"] == 1 and "Olá, ação" in nota["text"]
    nota["note"] = 3
    nota["background"]["rgb"] = 0xffffff
    c.execute("UPDATE document SET json=? WHERE id=1", (json.dumps(doc, ensure_ascii=False).encode(),))
PY
abrir; sleep .6; clique 188 183; esperar '^Quadro .*Nexo$'
capturar reaberto
# Na escala original, os centros mostram o fundo e entre eles o papel permanece íntegro.
test "$(convert "$dest/reaberto-$modo.png" -format '%[fx:p{257,267}.r<0.15&&p{257,275}.r>0.90&&p{257,282}.r<0.15]' info:)" = 1
echo "Recortes da folha conferidos."
registrar_consumo reaberto
# O segundo arraste usa a alça da linha e da seta, sem pressionar V.
passo=curvar_sem_trocar
for ferramenta in l a; do
  tecla "$ferramenta"; arrastar 490 162 846 162; arrastar 668 162 668 96
  tecla ctrl+s; sleep .5
  test "$(consulta)" = '7|4|1'
  python3 - "$db" "$ferramenta" <<'PY'
import json, sqlite3, sys
with sqlite3.connect(sys.argv[1]) as c:
    imagens = json.loads(c.execute("SELECT json FROM document WHERE id=1").fetchone()[0])["board"]["images"]
    forma = imagens[-1]["shape"]
    assert forma["kind"] == "Line" and (forma["heads"] != 0) == (sys.argv[2] == "a")
    assert abs(forma["bend"]["x"]) < 5 and forma["bend"]["y"] < -50, forma.get("bend")
PY
  capturar "curva-$ferramenta"
  tecla ctrl+z; tecla ctrl+z; tecla ctrl+s; sleep .5
  test "$(consulta)" = "$antes"
done
echo "Linha e seta curvadas sem V e desfeitas sem criar traço extra."
xdotool mousemove 688 402
for i in {1..12};do xdotool click --repeat 3 --delay 20 4;xdotool click --repeat 3 --delay 20 5;done
tecla ctrl+1; sleep .4
registrar_consumo depois_zoom
tecla ctrl+3; tecla ctrl+1; tecla ctrl+a; tecla Page_Up; tecla ctrl+z; tecla ctrl+s; sleep 0.5
fechar; test "$(consulta)" = "$antes"
# Somente nas preferências do usuário sintético do runner descartável.
passo=claro
preferencias="$dados/.preferencias.json"
test -s "$preferencias"
python3 - "$preferencias" <<'PY'
import json,sys
p=sys.argv[1]
with open(p,encoding="utf8") as f:
    dados=json.load(f)
assert dados["secoes"] == [True, True, True], dados.get("secoes")
dados.update(claro=True,animadas=False)
with open(p,'w',encoding='utf8') as f:
    json.dump(dados,f)
PY
abrir; sleep .6; capturar claro
# A tinta da marca nova é preta. O isqueiro fica fora da amostra.
test "$(convert "$dest/claro-$modo.png" -crop 40x48+45+20 +repage -colorspace Gray -format '%[fx:minima<0.05]' info:)" = 1
clique 1223 49; esperar '^Configura'; sleep .4; capturar configuracoes-claras
tecla Escape; esperar '^Nexo$'
clique 188 183; esperar '^Quadro .*Nexo$'
xdotool mousemove 43 176
sleep 1;foto_dica "$fotos/desativado.png"
sleep .6;foto_dica "$fotos/desativado-fim.png"
test "$(diferenca "$fotos/desativado.png" "$fotos/desativado-fim.png")" -lt 100
xdotool mousemove 670 391;tecla F1;esperar '^Ajuda do Nexo'
sleep .5; capturar claro-ajuda
tecla Escape; esperar '^Quadro .*Nexo$'
fechar; test "$(consulta)" = "$antes"
echo 'Tema claro reaberto, dicas automáticas desativadas e guia manual acessível.'
passo=dica_clara
# Compara a mesma ferramenta nos dois temas, também ampliada e com a granulação desligada.
for escala in 1 1.5; do
  python3 - "$preferencias" "$escala" <<'PY'
import json,sys
p=sys.argv[1]
with open(p,encoding="utf8") as f:
    dados=json.load(f)
dados.update(claro=True,animadas=True,grain=(sys.argv[2]=="1"),zoom_ui=float(sys.argv[2]))
with open(p,'w',encoding='utf8') as f:
    json.dump(dados,f)
PY
  abrir; clique 188 183; esperar '^Quadro .*Nexo$'
  if [[ $escala = 1 ]];then
    xdotool mousemove 43 302
  else
    xdotool mousemove 52 321
  fi
  sleep 1;capturar "dica-clara-$escala"
  foto_dica "$fotos/inicio-$escala.png"
  sleep .65;foto_dica "$fotos/movimento-$escala.png"
  test "$(diferenca "$fotos/inicio-$escala.png" "$fotos/movimento-$escala.png")" -gt 15
  if [[ $escala = 1 ]];then
    convert "$dest/dica-clara-$escala-$modo.png" -crop 255x68+102+347 +repage -format %c histogram:info:- > "$fotos/cores-claro"
    grep -i '#FAFAFA' "$fotos/cores-claro"
  fi
  xdotool mousemove 670 391
  fechar; test "$(consulta)" = "$antes"
done
echo "Dicas nos dois temas e com 150% de zoom da interface OK."
test ! -e "$HOME/quadros"
test ! -e "$HOME/.config/nexo"
if [[ $modo == flatpak ]]; then test ! -e "$HOME/.local/share/nexo"; fi
# O servidor X virtual sem GPU usa Cairo. O aviso exato do Mesa fica no log;
# qualquer outra mensagem de erro, inclusive de renderização, reprova a distribuição.
aviso_xvfb="MESA-EGL: warning: DRI3 error: Could not get DRI3 device"
if grep -Fqx "$aviso_xvfb" "$log";then echo "$aviso_xvfb (Xvfb com Cairo)";fi
if grep -Fvx "$aviso_xvfb" "$log" | grep -Ei 'panic|CRITICAL|ERROR|fatal|not found|Theme parser|CSS parser'; then exit 1;fi
cp "$db" "$dest/amostra-$modo.nexo"
echo "Nexo $v, $modo, janela, GIFs, edição, colagem, quadro misto e reabertura OK."
