import os

app = defines["app"]
files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.path.join(app, "Contents/Resources/Falcon.icns")
background = defines["background"]
window_rect = ((160, 120), (680, 442))
icon_locations = {"Falcon.app": (188, 192), "Applications": (492, 192)}
icon_size = 120
text_size = 14
