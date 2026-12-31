shell=("${SHELL:-/bin/sh}" -l)
if command -v tmux >/dev/null; then
  shell=(tmux new-session -A -s main)
fi

screens=(/dev/dri/card*)
if [ -e "${screens[0]}" ] && command -v xdg-terminal-exec >/dev/null; then
  exec cage -s -- xdg-terminal-exec "${shell[@]}"
fi

exec "${shell[@]}"
