#!/bin/zsh
# Makes the pictures and the film for the App Store in target/store. Needs uv, ffmpeg and Google Chrome
set -e
cd "${0:a:h}/.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
export MIXPLANNER_DEMO="${MIXPLANNER_DEMO:-$(mktemp -d)}"
[[ -d "$MIXPLANNER_DEMO/My Music" ]] || uv run -q demo/music.py "$MIXPLANNER_DEMO/My Music"
nice cargo test --test window -- store
out="$PWD/target/store"; mkdir -p "$out"
cp store/pictures.html site/archivo.woff2 "$MIXPLANNER_DEMO/"
for n in {1..5}; do
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --user-data-dir="$MIXPLANNER_DEMO/chrome" --allow-file-access-from-files --hide-scrollbars \
    --window-size=1440,900 --force-device-scale-factor=2 --virtual-time-budget=4000 --screenshot="$MIXPLANNER_DEMO/shot.png" "file://$MIXPLANNER_DEMO/pictures.html?n=$n" 2> /dev/null
  # Without the transparency Apple refuses
  ffmpeg -v error -y -i "$MIXPLANNER_DEMO/shot.png" -pix_fmt rgb24 "$out/$n.png"
done
# The film of `film.sh`, on the size Apple wants and with sound: a drop of one of the made-up tracks
[[ -f "$MIXPLANNER_DEMO/frames.raw" ]] || nice cargo test --test window -- demo
song="$(find "$MIXPLANNER_DEMO/My Music" -name "*Night Bus North*")"
ffmpeg -v error -y -f rawvideo -pix_fmt rgba -s 1774x1080 -r 20 -i "$MIXPLANNER_DEMO/frames.raw" -ss 60 -i "$song" -map 0:v -map 1:a -shortest -t 29.5 -r 30 \
  -vf "pad=1920:1080:(ow-iw)/2:0:0x1e1e1e,format=yuv420p" -af "loudnorm=I=-16,afade=t=in:d=0.6,afade=t=out:st=23:d=1.5" \
  -c:v libx264 -profile:v high -level 4.0 -crf 16 -maxrate 12M -bufsize 12M -c:a aac -b:a 256k -ac 2 -ar 48000 -movflags +faststart "$out/preview.mp4"
