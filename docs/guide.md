# Guide

Everything Mix Planner does. The short version is in the [README](../README.md).

- **Folders:** `ADD`, or drop a folder from Finder: any number of them, shown as a tree with everything inside. Press one to see only its tracks, with `⌘` several; the first number is how many fit the filters now. New and deleted files show up by themselves. The samples and backups inside Ableton projects are left out. The tracks of a disk that is not connected stay in the list, dim. Right mouse button: show in Finder, locate a folder that was moved (mixes, ratings and tags follow), remove.
- **Tags:** right mouse button on a folder, `Tag…`: a tag such as Energy holds for every track inside, also for those that come later. `TAGS` among the filters shows the tracks of all folders with it.
- **Traktor:** beat grids, ratings and plays are taken from its newest collection; the line under the folders chooses another one or none.
- **Find:** the list shows what goes after the track at the playhead (or after the last one, `GOES AFTER`): by key, and around the master tempo of that place. `P` or a click on the cover listens to a track without adding it, a click on its waveform plays from there, the arrow keys flip through. A key you choose yourself, there or by pressing it in the list, stays until `GOES AFTER` is set back. `EXACT` shows only the chosen key, `MATCHING` also those that go with it; `SMOOTH`, `ENERGY ↑`, `ENERGY ↓` and `MOOD` one kind of change each. `M` changes between exact and matching, `←` `→` step to the key beside.
- **Not all tracks there?** Above the list you read how many of all are shown and what leaves the others out, such as `11m exact · BPM ±6%`. `SHOW ALL` beside it takes all of that away.
- **Maybe:** `⚑` or `N` marks a track as a candidate for this mix; `⚑ MAYBE` shows only those. Each mix has its own.
- **Right mouse button** on a track: everything that can be done with it.
- **Sounds alike:** `S`, or `≈` on a track in the mix, lists the tracks nearest to it in kick, bass, groove and colour, in every key (the colour of the key still shows what fits; choosing a key narrows the list) and within the other filters. The first time the whole library is measured, a few minutes in the background.
- **Tracks Traktor has not analysed** get their BPM and key from this app, in the background when the library is read.
- **Rate and hide:** press the stars to rate; `×` at the end of a row never shows that track again (`HIDDEN` brings it back). Both are kept by this app, Traktor's collection is not changed.
- **Add:** drag a track onto the timeline, between any two others, or press `Enter`.
- **Arrange:** drag a track to change the overlap (far to the left it cuts the end of the one before), its edges to cut its start or end, the white line to move the bass swap, the dots to set how loud a track starts, how loud it is before the drop, and how loud the other goes on after it and ends. `VOLUME`, `LOW`, `MID` and `HIGH` at the top choose which of them the dots change. All of it snaps to 4 beats, with `Shift` to the 32s.
- **What is it?** Rest the pointer on a button of a track to read what it does, or press the right mouse button on the track: everything is there in words. `☰` shows the track in the list below. Tracks that are in the mix are marked `IN MIX` there, after those that are not.
- **Cut:** `I` makes the track under the playhead start there, `O` makes it end there; the 32s of the transition stay together.
- **Loop:** press `LOOP` (`L`), then drag over the bars of a track that are to repeat, with `Shift` by 32s. They play twice; `−` and `+` beside set how often, up to 32 times, `½` and `2×` how long, down to a single beat. Press a loop to see its buttons again. The green strip under the waveform does the same by hand: drag it to another place, the end of its first pass for the length, its very end for the times. `×`, `⌫` or a double click on the strip takes it away. What follows moves along, and a loop always adds whole bars, so the tracks stay on the beat: a single beat plays 5, 9, 13… times. The MP3 has the loops; playlists for DJ software do not.
- **Key:** `KEY` at the top shows a line on every track. Drag it up or down to play the track in another key, a semitone at a time, up to 6. Press the line where the key should change, a break for example, and drag what is after it; drag the point to move the place, double click removes it. The keys between two tracks tell at once whether they still go together, and the list offers what fits the new key. A semitone or two are hardly heard; further away voices and kicks begin to sound different. The tempo stays.
- **Volume:** the loud parts of all tracks are brought to the same loudness (LUFS) by themselves. `VOL` in the title line of a track is what that takes; drag it up or down, or press it, to make the track louder or quieter by hand, up to 12 dB. It is then lime. `As loud as the others` sets it back. How loud a track is during a transition is set by the dots.
- **Tempo:** `TEMPO LINE` (`LINE` in a smaller window) beside the master tempo shows the line of the master tempo: press it to add a point, drag the point, double click removes it. The master field then shows the tempo at the playhead. Both tracks stay on the beat while it changes.
- **Listen:** double click anywhere on the timeline, or `Space`. It plays at once; the rest of the track is read meanwhile. `FOLLOW` (`F`) runs the view along with the playhead, which stays in the middle; scrolling pauses it until you press it again or play from somewhere. Tracks play at the master tempo in their own key (key lock).
- **32 grid:** worked out from the whole track. `32?` in yellow means the analysis is unsure: `◀ ▶` moves it by a bar, with `Shift` by a beat, and the correction is kept.
- **Save:** `SAVE` or `⌘S` asks for a name; after that the mix saves itself. `MIXES` opens the others. `↶` `↷` (`⌘Z`, `⌘⇧Z`) undo and redo the last 200 steps, also after the app was closed: they are kept with the mix. A mix opens the way it was left: zoom, place, playhead and filters.

## Export

`EXPORT` at the top writes the open mix into a folder you choose: the whole of it as an MP3 (320 kbit/s) the way it sounds here, with your transitions, tempo and EQ. The button shows how far it is. The `Export` line under the folders has the folder and what to write: the MP3, and playlists for DJ software if you want them. Your collections are not touched.

- **Now:** the button, or `⌘E`.
- **Auto:** tick it, and the files follow the mix by themselves, a minute after a change at the latest. The button counts down to it. What was not finished when you quit goes on the next time the mix is open. The mix needs a name first. A file in the folder that is not from Mix Planner is never written over. In a folder that is kept online, every new MP3 is sent there whole.
- **Once, somewhere else:** `MIXES`, then what you want.

How to take the playlists in:

- **rekordbox:** in rekordbox open *Preferences → Advanced → Database*, choose the saved file under *rekordbox xml*, and turn on *rekordbox xml* under *Preferences → View → Layout*. The playlist is then in the tree on the left; drag it to your playlists. The mix points come as memory cues named In, Swap in, Next in, Swap out and Out. If rekordbox asks whether to load the information of the tracks from the file, answering yes replaces the cues and grids you already have for them.
- **Serato:** save into `Music/_Serato_/Subcrates` (offered by itself if you use Serato on this Mac) while Serato is closed. The mix is a crate the next time it opens. Tracks on another drive belong into `_Serato_/Subcrates` on that drive.
- **Traktor and others:** right click *Playlists* in Traktor, *Import Playlist*, and choose the `.m3u8` file.
