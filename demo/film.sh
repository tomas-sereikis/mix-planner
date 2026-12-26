#!/bin/zsh
# Makes site/demo.mp4, site/demo.gif and the pictures of the site. Needs uv and ffmpeg
set -e
cd "${0:a:h}/.."
export PATH="$HOME/.cargo/bin:$PATH"
export MIXPLANNER_DEMO="${MIXPLANNER_DEMO:-$(mktemp -d)}"
[[ -d "$MIXPLANNER_DEMO/My Music" ]] || uv run -q demo/music.py "$MIXPLANNER_DEMO/My Music"
cargo test --test window -- demo
film=(-f rawvideo -pix_fmt rgba -s 1774x1080 -r 20 -i "$MIXPLANNER_DEMO/frames.raw")
ffmpeg -v error -y $film -c:v libx264 -crf 22 -preset slow -pix_fmt yuv420p -movflags +faststart site/demo.mp4
uv run -q demo/excerpts.py "$MIXPLANNER_DEMO/My Music"
ffmpeg -v error -y $film -filter_complex "fps=10,scale=1000:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" site/demo.gif
for name in whole transition; do
  ffmpeg -v error -y -i "$MIXPLANNER_DEMO/$name.png" -q:v 3 "site/$name.jpg"
done
ls -lh site
