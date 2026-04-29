# vhs tape for the jcv README demo.
#
# Render with:
#   cargo build --release        # build first; the tape doesn't
#   vhs docs/demo.tape           # writes docs/demo.gif

Output docs/demo.gif

Set Shell "bash"
Set FontSize 16
Set Width 1200
Set Height 720
Set Theme "Dracula"
Set TypingSpeed 60ms
Set PlaybackSpeed 1.0

# Skip the prompt and shell prelude so the GIF starts on the TUI.
Hide
Type "clear" Enter
Show
Sleep 200ms

Type "./target/release/jcv tests/fixtures/all-node-types.canvas" Enter
Sleep 2000ms

# Pan around the canvas.
Type "llll"
Sleep 400ms
Type "jjjj"
Sleep 400ms
Type "hhhh"
Sleep 400ms
Type "kkkk"
Sleep 600ms

# Zoom in, then back out.
Type "+++"
Sleep 800ms
Type "---"
Sleep 600ms

# Help overlay.
Type "?"
Sleep 2000ms
Type "?"
Sleep 400ms

# Quit cleanly.
Type "q"
Sleep 500ms
